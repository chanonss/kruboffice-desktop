use super::{
    Cell, CellRef, CfOperator, EngineError, ErrorStyle, Json, RangeRef, Result, Session, Validation, ValidationKind, Value, Workbook, bad,
    bool_param, cell_param, edit, json, ok, str_param, target_ranges, target_sheet,
};

// ---------------------------------------------------------------- validation

fn op_param(s: Option<&str>) -> CfOperator {
    match s.unwrap_or("between") {
        "notBetween" => CfOperator::NotBetween,
        "equal" => CfOperator::Equal,
        "notEqual" => CfOperator::NotEqual,
        "greater" | "greaterThan" => CfOperator::Greater,
        "less" | "lessThan" => CfOperator::Less,
        "greaterOrEqual" | "greaterThanOrEqual" => CfOperator::GreaterOrEqual,
        "lessOrEqual" | "lessThanOrEqual" => CfOperator::LessOrEqual,
        _ => CfOperator::Between,
    }
}

/// Removes a set of cuts from one validation range in a row sweep, updating the result once
/// instead of fragmenting it again for every cut.
fn subtract_ranges(r: RangeRef, cuts: &[RangeRef]) -> Vec<RangeRef> {
    let mut events = std::collections::BTreeMap::<u64, Vec<((u32, u32), bool)>>::new();
    for cut in cuts {
        let Some(i) = r.intersection(cut) else { continue };
        let columns = (i.start.col, i.end.col);
        events.entry(u64::from(i.start.row)).or_default().push((columns, true));
        events.entry(u64::from(i.end.row) + 1).or_default().push((columns, false));
    }
    if events.is_empty() {
        return vec![r];
    }
    events.entry(u64::from(r.end.row) + 1).or_default();

    let mut active = std::collections::BTreeMap::<(u32, u32), usize>::new();
    let mut out: Vec<RangeRef> = Vec::new();
    let mut last_by_columns = std::collections::BTreeMap::<(u32, u32), usize>::new();
    let mut previous_row = u64::from(r.start.row);
    for (row, changes) in events {
        if previous_row < row {
            let start_row = previous_row as u32;
            let end_row = (row - 1).min(u64::from(r.end.row)) as u32;
            let mut covered = Vec::<(u32, u32)>::new();
            for &(start, end) in active.keys() {
                match covered.last_mut() {
                    Some(last) if start <= last.1.saturating_add(1) => last.1 = last.1.max(end),
                    _ => covered.push((start, end)),
                }
            }
            let mut next_col = u64::from(r.start.col);
            let mut remaining = Vec::new();
            for (start, end) in covered {
                if next_col < u64::from(start) {
                    remaining.push((next_col as u32, start - 1));
                }
                next_col = u64::from(end) + 1;
            }
            if next_col <= u64::from(r.end.col) {
                remaining.push((next_col as u32, r.end.col));
            }
            for (start_col, end_col) in remaining {
                let columns = (start_col, end_col);
                if let Some(&index) = last_by_columns.get(&columns)
                    && out[index].end.row.saturating_add(1) == start_row
                {
                    out[index].end.row = end_row;
                } else {
                    let index = out.len();
                    out.push(RangeRef::new(CellRef::new(start_row, start_col), CellRef::new(end_row, end_col)));
                    last_by_columns.insert(columns, index);
                }
            }
        }
        for (columns, add) in changes {
            if add {
                *active.entry(columns).or_default() += 1;
            } else if let Some(count) = active.get_mut(&columns) {
                *count -= 1;
                if *count == 0 {
                    active.remove(&columns);
                }
            }
        }
        previous_row = row;
    }
    out
}

/// Removes the cells of `cuts` from every validation, keeping the rest of each rule's ranges.
/// When the rule's top-left cell goes, its relative formulas are rewritten for the new top-left
/// cell, so the cells left keep checking the same cells.
pub(in super::super) fn remove_validation_cells(validations: &mut Vec<Validation>, cuts: &[RangeRef]) {
    for dv in validations.iter_mut() {
        let before = RangeRef::top_left(&dv.ranges);
        dv.ranges = dv.ranges.iter().flat_map(|r| subtract_ranges(*r, cuts)).collect();
        if let (Some(from), Some(to)) = (before, RangeRef::top_left(&dv.ranges)) {
            dv.f1 = move_rule_formula(&dv.f1, from, to);
            dv.f2 = dv.f2.take().map(|f| move_rule_formula(&f, from, to));
            if let Some(dep) = dv.list.depends.as_mut() {
                dep.parent = move_rule_formula(&dep.parent, from, to);
            }
        }
    }
    validations.retain(|d| !d.ranges.is_empty());
}

pub(super) fn validation(s: &mut Session, p: &Json) -> Result<Json> {
    let ranges = target_ranges(s, p)?;
    let sheet = target_sheet(s, p)?;
    if bool_param(p, "clear").unwrap_or(false) {
        return edit(s, |cx| {
            let sh = cx.sheet_mut(sheet)?;
            remove_validation_cells(&mut sh.validations, &ranges);
            Ok(Json::Null)
        });
    }
    let Some(kind) = str_param(p, "type") else {
        s.ui_requests.push(crate::UiRequest::Dialog("dataValidation".into(), json!({})));
        return ok();
    };
    let kind = match kind {
        "whole" => ValidationKind::Whole,
        "decimal" => ValidationKind::Decimal,
        "list" => ValidationKind::List,
        "date" => ValidationKind::Date,
        "time" => ValidationKind::Time,
        "textLength" => ValidationKind::TextLength,
        "custom" => ValidationKind::Custom,
        "any" => ValidationKind::Any,
        // An unknown type used to give an "any value" rule, saved as `type="none"`: no validation.
        other => return Err(bad("data.validation", format!("unknown type `{other}` (any, whole, decimal, list, date, time, textLength, custom)"))),
    };
    if kind == ValidationKind::List && str_param(p, "formula1").is_none_or(|f| f.trim().trim_start_matches('=').is_empty()) {
        return Err(bad("data.validation", "a list validation needs `formula1`"));
    }
    const OPERATORS: [&str; 12] = [
        "between",
        "notBetween",
        "equal",
        "notEqual",
        "greater",
        "greaterThan",
        "less",
        "lessThan",
        "greaterOrEqual",
        "greaterThanOrEqual",
        "lessOrEqual",
        "lessThanOrEqual",
    ];
    if let Some(op) = str_param(p, "operator").filter(|op| !OPERATORS.contains(op)) {
        return Err(bad("data.validation", format!("unknown operator `{op}` ({})", OPERATORS.join(", "))));
    }
    let error_style = match str_param(p, "errorStyle") {
        None | Some("stop") => ErrorStyle::Stop,
        Some("warning") => ErrorStyle::Warning,
        Some("information") => ErrorStyle::Information,
        Some(other) => return Err(bad("data.validation", format!("unknown errorStyle `{other}` (stop, warning, information)"))),
    };
    let f1 = str_param(p, "formula1").unwrap_or("");
    let f1 = if kind == ValidationKind::List { list_source(f1) } else { f1.trim_start_matches('=').to_string() };
    let dv = Validation {
        ranges: ranges.clone(),
        kind,
        op: op_param(str_param(p, "operator")),
        f1,
        f2: str_param(p, "formula2").map(|f| f.trim_start_matches('=').to_string()),
        allow_blank: bool_param(p, "ignoreBlank").unwrap_or(true),
        in_cell_dropdown: bool_param(p, "dropdown").unwrap_or(true),
        input_title: str_param(p, "inputTitle").unwrap_or("").into(),
        input_message: str_param(p, "inputMessage").unwrap_or("").into(),
        show_input: true,
        error_title: str_param(p, "errorTitle").unwrap_or("").into(),
        error_message: str_param(p, "errorMessage").unwrap_or("").into(),
        error_style,
        show_error: true,
        list: Default::default(),
    };
    edit(s, |cx| {
        let sh = cx.sheet_mut(sheet)?;
        // A dropdown's own options (no repeat, one of each, dependent) stay when the rule is
        // edited as a list in Data Validation; a dependent list keeps following its cell only
        // while its source is the one the Dropdown dialog wrote.
        let mut dv = dv.clone();
        if dv.kind == ValidationKind::List
            && let Some(old) = RangeRef::top_left(&ranges)
                .and_then(|c| sh.validations.iter().find(|o| o.kind == ValidationKind::List && o.ranges.iter().any(|r| r.contains(c))))
        {
            dv.list = old.list.clone();
            if old.f1 != dv.f1 {
                dv.list.depends = None;
            }
        }
        remove_validation_cells(&mut sh.validations, &ranges);
        sh.validations.push(dv);
        Ok(Json::Null)
    })
}

/// Longest literal list Excel keeps in a file (its `formula1` limit): a longer one is refused.
const LITERAL_LIST_MAX: usize = 255;

/// An absolute A1 reference to `r`, with `sheet` (already quoted) in front when given.
fn abs_ref(sheet: Option<&str>, r: RangeRef) -> String {
    let a = |c: CellRef| format!("${}${}", gridcraft_core::col_to_letters(c.col), c.row + 1);
    let body = if r.is_single() { a(r.start) } else { format!("{}:{}", a(r.start), a(r.end)) };
    match sheet {
        Some(s) => format!("{s}!{body}"),
        None => body,
    }
}

/// A column of `p[key]`: a zero-based number, or a letter or header text resolved by the caller.
fn column_param(p: &Json, key: &str) -> Option<u32> {
    match p.get(key)? {
        Json::Number(n) => n.as_u64().and_then(|n| u32::try_from(n).ok()),
        Json::String(t) => {
            let t = t.trim();
            t.parse::<u32>().ok().or_else(|| gridcraft_core::letters_to_col(&t.to_ascii_uppercase()))
        }
        _ => None,
    }
}

/// Data › Dropdown: a list rule made without formulas. Its entries are typed (`items`), a range
/// (`source`), or the rows of a table that match another cell (`depends`); `noRepeat` leaves out
/// entries chosen in the rule's other cells and `unique` lists repeated entries once.
pub(super) fn dropdown(s: &mut Session, p: &Json) -> Result<Json> {
    const ID: &str = "data.dropdown";
    let ranges = target_ranges(s, p)?;
    let sheet = target_sheet(s, p)?;
    if bool_param(p, "clear").unwrap_or(false) {
        return edit(s, |cx| {
            let sh = cx.sheet_mut(sheet)?;
            let before = sh.validations.len();
            let cut: Vec<RangeRef> = ranges.clone();
            // Only list rules go: another kind of rule on the same cells is not a dropdown.
            let (lists, mut others): (Vec<Validation>, Vec<Validation>) =
                std::mem::take(&mut sh.validations).into_iter().partition(|d| d.kind == ValidationKind::List);
            let mut lists = lists;
            remove_validation_cells(&mut lists, &cut);
            others.extend(lists);
            sh.validations = others;
            Ok(json!({"removed": before.saturating_sub(sh.validations.len())}))
        });
    }
    let items: Option<Vec<String>> = p.get("items").and_then(Json::as_array).map(|a| {
        a.iter()
            .filter_map(|x| x.as_str().map(|t| t.trim().to_string()).or_else(|| x.as_f64().map(|n| n.to_string())))
            .filter(|t| !t.is_empty())
            .collect()
    });
    let source = str_param(p, "source").map(|t| t.trim().trim_start_matches('=').to_string()).filter(|t| !t.is_empty());
    let depends = p.get("depends").filter(|d| d.is_object());
    if items.is_none() && source.is_none() && depends.is_none() {
        s.ui_requests.push(crate::UiRequest::Dialog("dropdown".into(), json!({})));
        return ok();
    }
    let mut list = gridcraft_model::ListOptions {
        no_repeat: bool_param(p, "noRepeat").unwrap_or(false),
        unique: bool_param(p, "unique").unwrap_or(false),
        depends: None,
    };
    let f1 = if let Some(dep) = depends {
        let parent = str_param(dep, "parent").map(|t| t.trim().trim_start_matches('=').to_string()).filter(|t| !t.is_empty());
        let parent = parent.ok_or_else(|| bad(ID, "`depends.parent` is the cell the list follows (`B2`)"))?;
        if gridcraft_core::CellRef::parse(gridcraft_core::split_sheet(&parent).1.replace('$', "").as_str()).is_none() {
            return Err(bad(ID, format!("`depends.parent` must be one cell, not `{parent}`")));
        }
        let table = str_param(dep, "table").map(|t| t.trim().trim_start_matches('=').to_string()).unwrap_or_default();
        let (tsheet, body) = gridcraft_core::split_sheet(&table);
        let Some(tr) = RangeRef::parse(&body.replace('$', "")) else {
            return Err(bad(ID, format!("`depends.table` must be a range (`Data!A1:C900`), not `{table}`")));
        };
        if tr.width() < 2 {
            return Err(bad(ID, "`depends.table` needs at least two columns: the one to match and the one to list"));
        }
        let header = bool_param(dep, "header").unwrap_or(false);
        let match_col = column_param(dep, "matchColumn").unwrap_or(0);
        let show_col = column_param(dep, "showColumn").unwrap_or(1);
        if match_col >= tr.width() || show_col >= tr.width() {
            return Err(bad(ID, format!("columns are counted from 0 within the table: it has {} (0–{})", tr.width(), tr.width() - 1)));
        }
        let quoted = tsheet.as_deref().map(gridcraft_core::quote_sheet);
        let table = abs_ref(quoted.as_deref(), tr);
        // Excel has no dependent list of its own: the file gets a source that lists the matching
        // rows when the table keeps each group together (OFFSET from the first match, COUNTIF
        // rows long). KhitKrub itself reads `depends`, so an unsorted table works here.
        let data_top = tr.start.row + u32::from(header && tr.height() > 1);
        let col =
            |c: u32| abs_ref(quoted.as_deref(), RangeRef::new(CellRef::new(data_top, tr.start.col + c), CellRef::new(tr.end.row, tr.start.col + c)));
        let (m, w) = (col(match_col), col(show_col));
        list.depends = Some(gridcraft_model::ListDepends {
            parent: parent.clone(),
            table,
            match_col,
            show_col,
            header,
            clear_on_change: bool_param(dep, "clearOnChange").unwrap_or(true),
        });
        format!("=OFFSET(INDEX({w},MATCH({parent},{m},0)),0,0,MAX(1,COUNTIF({m},{parent})),1)")
    } else if let Some(source) = source {
        let (sh, body) = gridcraft_core::split_sheet(&source);
        let Some(r) = RangeRef::parse(&body.replace('$', "")) else {
            return Err(bad(ID, format!("`source` must be a range (`A2:A9` or `Sheet2!A2:A9`), not `{source}`")));
        };
        let quoted = sh.as_deref().map(gridcraft_core::quote_sheet);
        format!("={}", abs_ref(quoted.as_deref(), r))
    } else {
        let items = items.unwrap_or_default();
        if items.is_empty() {
            return Err(bad(ID, "`items` is empty: type at least one entry"));
        }
        if let Some(bad_item) = items.iter().find(|t| t.contains(',')) {
            return Err(bad(ID, format!("an entry can't hold a comma (`{bad_item}`): put the entries in cells and use `source`")));
        }
        let joined = items.join(",");
        if joined.chars().count() > LITERAL_LIST_MAX {
            return Err(bad(ID, format!("typed entries may total {LITERAL_LIST_MAX} characters: put a longer list in cells and use `source`")));
        }
        format!("\"{}\"", joined.replace('"', "\"\""))
    };
    let strict = bool_param(p, "strict").unwrap_or(true);
    let dv = Validation {
        ranges: ranges.clone(),
        kind: ValidationKind::List,
        f1,
        allow_blank: true,
        in_cell_dropdown: true,
        // "Other values may be typed": Excel's Information style lets them through after a note,
        // so the file behaves the same there.
        error_style: if strict { ErrorStyle::Stop } else { ErrorStyle::Information },
        show_error: strict,
        list,
        ..Validation::default()
    };
    edit(s, |cx| {
        let sh = cx.sheet_mut(sheet)?;
        remove_validation_cells(&mut sh.validations, &ranges);
        sh.validations.push(dv.clone());
        Ok(Json::Null)
    })
}

/// The rules of the Dropdown dialog for the active cell, as `data.dropdown` takes them back
/// (`{}` when the cell has no list rule).
pub fn dropdown_settings(wb: &Workbook, sheet: usize, at: CellRef) -> Json {
    let Some(dv) =
        wb.sheet(sheet).and_then(|sh| sh.validations.iter().find(|d| d.kind == ValidationKind::List && d.ranges.iter().any(|r| r.contains(at))))
    else {
        return json!({});
    };
    let ranges: Vec<String> = dv.ranges.iter().map(RangeRef::a1).collect();
    let mut v = json!({
        "range": ranges.join(","),
        "noRepeat": dv.list.no_repeat,
        "unique": dv.list.unique,
        "strict": dv.show_error && dv.error_style == ErrorStyle::Stop,
    });
    if let Some(dep) = &dv.list.depends {
        v["depends"] = json!({"parent": dep.parent, "table": dep.table, "matchColumn": dep.match_col, "showColumn": dep.show_col, "header": dep.header, "clearOnChange": dep.clear_on_change});
    } else if is_literal_list(dv.f1.trim()) {
        let items = source_items(wb, sheet, RangeRef::top_left(&dv.ranges).unwrap_or(at), dv);
        v["items"] = json!(items);
    } else {
        v["source"] = json!(dv.f1.trim().trim_start_matches('='));
    }
    v
}

/// After `cells` changed on `sheet`: the dependent lists that follow one of them lose the values
/// that no longer fit (a district left behind when the province changed), when their rule says so.
/// Returns the cells cleared.
pub(in super::super) fn clear_stale_dependents(wb: &mut Workbook, sheet: usize, cells: &[CellRef]) -> Vec<CellRef> {
    let mut cleared = Vec::new();
    if cells.is_empty() || cells.len() > 10_000 {
        return cleared;
    }
    // Levels chain (province → district → subdistrict): clearing a district clears its subdistrict.
    let mut changed: Vec<CellRef> = cells.to_vec();
    for _round in 0..8 {
        let Some(sh) = wb.sheet(sheet) else { return cleared };
        let mut to_clear = Vec::new();
        for dv in sh.validations.iter().filter(|d| d.list.depends.as_ref().is_some_and(|x| x.clear_on_change)) {
            let Some(dep) = &dv.list.depends else { continue };
            if gridcraft_core::split_sheet(&dep.parent).0.is_some() {
                continue;
            }
            let Some(first) = RangeRef::top_left(&dv.ranges) else { continue };
            let Some(parent) = CellRef::parse(&dep.parent.replace('$', "")) else { continue };
            let (col_abs, row_abs) = ref_absolute(&dep.parent);
            for &c in &changed {
                // The rule's cells that follow `c`: shift the parent from the top-left to each cell.
                for r in &dv.ranges {
                    let rows: Vec<u32> = if row_abs {
                        if c.row == parent.row { (r.start.row..=r.end.row).collect() } else { vec![] }
                    } else {
                        let row = (i64::from(c.row) - i64::from(parent.row) + i64::from(first.row)) as u32;
                        if (r.start.row..=r.end.row).contains(&row) { vec![row] } else { vec![] }
                    };
                    let cols: Vec<u32> = if col_abs {
                        if c.col == parent.col { (r.start.col..=r.end.col).collect() } else { vec![] }
                    } else {
                        let col = i64::from(c.col) - i64::from(parent.col) + i64::from(first.col);
                        if col >= 0 && (i64::from(r.start.col)..=i64::from(r.end.col)).contains(&col) { vec![col as u32] } else { vec![] }
                    };
                    if rows.len().saturating_mul(cols.len()) > 10_000 {
                        continue;
                    }
                    for &row in &rows {
                        for &col in &cols {
                            let at = CellRef::new(row, col);
                            let v = sh.value(at);
                            if v.is_empty() {
                                continue;
                            }
                            let text = v.display();
                            if !list_info(wb, sheet, at, dv).items.iter().any(|x| x.eq_ignore_ascii_case(&text)) {
                                to_clear.push(at);
                            }
                        }
                    }
                }
            }
        }
        to_clear.sort_by_key(|c| (c.row, c.col));
        to_clear.dedup();
        if to_clear.is_empty() {
            break;
        }
        let Some(sh) = wb.sheet_mut(sheet) else { return cleared };
        for &c in &to_clear {
            let style = sh.style_id(c);
            sh.set_cell(c, Cell { style, ..Cell::default() });
        }
        cleared.extend(to_clear.iter().copied());
        changed = to_clear;
    }
    cleared
}

/// Whether a one-cell reference's column and row are absolute (`$B2` → (true, false)).
fn ref_absolute(r: &str) -> (bool, bool) {
    let r = r.trim();
    let col_abs = r.starts_with('$');
    let rest = r.trim_start_matches('$');
    let row_abs = rest.trim_start_matches(|c: char| c.is_ascii_alphabetic()).starts_with('$');
    (col_abs, row_abs)
}

/// Whether a list rule's source is a literal list (`"a,b"`, or `a,b` typed without quotes) rather
/// than a reference or a name to evaluate.
fn is_literal_list(f: &str) -> bool {
    f.starts_with('"')
        || (!f.contains('!')
            && gridcraft_formula::parse(f).map(|e| !matches!(e, gridcraft_formula::Expr::Ref(_) | gridcraft_formula::Expr::Name(_))).unwrap_or(true))
}

/// A list rule's source as a file stores it. A literal list typed without quotes, as in Excel's
/// Source box (`Open,In progress,Closed`), becomes the quoted string Excel saves
/// (`"Open,In progress,Closed"`, inner quotes doubled); unquoted, the file would read it as a
/// formula. A formula (`=…`), a reference, a name or an already quoted list is kept as before.
fn list_source(f: &str) -> String {
    let t = f.trim();
    if t.is_empty() || t.starts_with('=') || t.starts_with('"') || !is_literal_list(t) {
        return f.trim_start_matches('=').to_string();
    }
    format!("\"{}\"", t.replace('"', "\"\""))
}

/// List entries of a list validation (literal or from a range) for the cell `at`. A relative
/// source is written for the rule's top-left cell and read from `at`, as in Excel (`=$B1:$B3` on
/// A1:A9 lists B5:B7 at A5).
fn source_items(wb: &Workbook, sheet: usize, at: CellRef, dv: &Validation) -> Vec<String> {
    let f = dv.f1.trim();
    if is_literal_list(f) {
        // A quoted list is a string literal: `""` inside stands for one `"`.
        let items = match f.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
            Some(body) => body.replace("\"\"", "\""),
            None => f.trim_matches('"').to_string(),
        };
        return items.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    }
    let first = RangeRef::top_left(&dv.ranges).unwrap_or(at);
    match gridcraft_calc::evaluate(wb, sheet, at, &formula_at(f, first, at)) {
        Value::Array(a) => a.data.iter().filter(|v| !v.is_empty()).map(Value::display).collect(),
        v if !v.is_empty() && !v.is_error() => vec![v.display()],
        _ => vec![],
    }
}

/// What a list rule's dropdown shows at one cell: the entries it offers, how many the list holds
/// before used ones are left out, and how many of those are already chosen elsewhere
/// ("no repeat" lists).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListInfo {
    pub items: Vec<String>,
    pub total: usize,
    pub used: usize,
}

/// List entries of a list validation for the cell `at`, as its dropdown offers them.
pub fn list_items(wb: &Workbook, sheet: usize, at: CellRef, dv: &Validation) -> Vec<String> {
    list_info(wb, sheet, at, dv).items
}

/// The entries of a list rule at `at` with the dropdown options applied: a dependent list's rows
/// for the cell it follows, one of each entry when asked, and no entry chosen in another cell of
/// the rule when it must not repeat.
pub fn list_info(wb: &Workbook, sheet: usize, at: CellRef, dv: &Validation) -> ListInfo {
    let mut items = match &dv.list.depends {
        Some(dep) => dependent_items(wb, sheet, at, dv, dep),
        None => source_items(wb, sheet, at, dv),
    };
    if dv.list.unique || dv.list.no_repeat || dv.list.depends.is_some() {
        let mut seen = std::collections::HashSet::new();
        items.retain(|x| seen.insert(x.to_lowercase()));
    }
    let total = items.len();
    let mut used = 0;
    if dv.list.no_repeat {
        let taken = taken_values(wb, sheet, at, dv);
        items.retain(|x| !taken.contains(&x.to_lowercase()));
        used = total - items.len();
    }
    ListInfo { items, total, used }
}

/// Cells a "no repeat" rule reads for chosen values, at most: past it, the rest are not looked at.
const TAKEN_SCAN_LIMIT: usize = 100_000;

/// The values (lowercased) chosen in the rule's other cells.
fn taken_values(wb: &Workbook, sheet: usize, at: CellRef, dv: &Validation) -> std::collections::HashSet<String> {
    let mut taken = std::collections::HashSet::new();
    let Some(sh) = wb.sheet(sheet) else { return taken };
    let mut budget = TAKEN_SCAN_LIMIT;
    for r in &dv.ranges {
        for (c, cell) in sh.cells.iter_range(*r) {
            if budget == 0 {
                return taken;
            }
            budget -= 1;
            if c != at && !cell.value.is_empty() && !cell.value.is_error() {
                taken.insert(cell.value.display().to_lowercase());
            }
        }
    }
    taken
}

/// The rows of a dependent list's table whose match column holds the value of the cell it follows.
fn dependent_items(wb: &Workbook, sheet: usize, at: CellRef, dv: &Validation, dep: &gridcraft_model::ListDepends) -> Vec<String> {
    let first = RangeRef::top_left(&dv.ranges).unwrap_or(at);
    let key = gridcraft_calc::evaluate(wb, sheet, at, &formula_at(dep.parent.trim_start_matches('='), first, at));
    if key.is_empty() || key.is_error() {
        return vec![];
    }
    let key = key.display().trim().to_lowercase();
    let Value::Array(table) = gridcraft_calc::evaluate(wb, sheet, at, dep.table.trim_start_matches('=')) else { return vec![] };
    let (m, w) = (dep.match_col as usize, dep.show_col as usize);
    if m >= table.cols || w >= table.cols {
        return vec![];
    }
    let skip = usize::from(dep.header);
    (skip..table.rows)
        .filter_map(|r| {
            let row = table.data.get(r * table.cols..(r + 1) * table.cols)?;
            let (k, v) = (row.get(m)?, row.get(w)?);
            (!v.is_empty() && !v.is_error() && k.display().trim().to_lowercase() == key).then(|| v.display())
        })
        .collect()
}

/// Checks typed input against the validation of a cell. `Ok(None)` = valid.
pub fn check_validation(wb: &Workbook, sheet: usize, at: CellRef, input: &str) -> Option<(Validation, String)> {
    let sh = wb.sheet(sheet)?;
    let dv = sh.validations.iter().find(|d| d.ranges.iter().any(|r| r.contains(at)))?;
    if dv.kind == ValidationKind::Any || !dv.show_error {
        return None;
    }
    if input.is_empty() && dv.allow_blank {
        return None;
    }
    let v = gridcraft_core::parse::parse_input(input, wb.date_system).value;
    // The formulas are written for the top-left cell of all the areas and see the value being entered,
    // as in Excel (a custom `=A1>10` on A1:A9 checks A5's new value at A5).
    let first = RangeRef::top_left(&dv.ranges).unwrap_or(at);
    let original = wb;
    let entered;
    let wb = if sh.value(at) == v {
        wb
    } else {
        let mut w = wb.clone();
        if let Some(sh) = w.sheet_mut(sheet) {
            let style = sh.style_id(at);
            sh.cells.set(at, Cell { value: v.clone(), style, ..Default::default() });
        }
        entered = w;
        &entered
    };
    let eval = |f: &str| gridcraft_calc::evaluate(wb, sheet, at, &formula_at(f, first, at));
    let num = |f: &str| eval(f).to_number().ok();
    let ok = match dv.kind {
        // The list is the one the dropdown showed before the entry, as in Excel: a source that takes
        // in the cell itself (`=$A1:$A2` on A2:A3 is A2:A3 at A3) doesn't list the value being typed.
        ValidationKind::List => {
            let info = list_info(original, sheet, at, dv);
            if info.items.iter().any(|x| x.eq_ignore_ascii_case(input)) {
                true
            } else if dv.list.no_repeat && dv.error_message.is_empty() && taken_values(original, sheet, at, dv).contains(&input.to_lowercase()) {
                return Some((dv.clone(), "This entry is already chosen in another cell of the list.".to_string()));
            } else {
                false
            }
        }
        ValidationKind::Custom => eval(&dv.f1).to_bool().unwrap_or(false),
        ValidationKind::TextLength => {
            let n = input.chars().count() as f64;
            compare_op(dv.op, n, num(&dv.f1), dv.f2.as_deref().and_then(num))
        }
        _ => match v.as_f64() {
            Some(n) => {
                if dv.kind == ValidationKind::Whole && n.fract() != 0.0 {
                    false
                } else {
                    compare_op(dv.op, n, num(&dv.f1), dv.f2.as_deref().and_then(num))
                }
            }
            None => false,
        },
    };
    if ok {
        return None;
    }
    let msg = if dv.error_message.is_empty() {
        "This value doesn't match the data validation restrictions defined for this cell.".to_string()
    } else {
        dv.error_message.clone()
    };
    Some((dv.clone(), msg))
}

/// A formula written for `first`, as seen from `at` (relative references shifted).
fn formula_at(f: &str, first: CellRef, at: CellRef) -> String {
    if first == at {
        return f.to_string();
    }
    match gridcraft_formula::parse(f.trim_start_matches('=')) {
        Ok(e) => gridcraft_formula::print(&gridcraft_formula::adjust::shift_relative(
            e,
            at.row as i64 - first.row as i64,
            at.col as i64 - first.col as i64,
        )),
        Err(_) => f.to_string(),
    }
}

/// Moves the relative references of a rule formula written for `first` so it reads the same cells from `to`
/// (pasting a rule); text without relative references (constants, literal lists) stays as typed.
pub(in super::super) fn move_rule_formula(f: &str, first: CellRef, to: CellRef) -> String {
    if first == to {
        return f.to_string();
    }
    let moved = formula_at(f, first, to);
    let has_relative = gridcraft_formula::parse(f.trim_start_matches('=')).is_ok_and(|e| gridcraft_formula::print(&e) != moved);
    let eq = if f.starts_with('=') { "=" } else { "" };
    if has_relative { format!("{eq}{moved}") } else { f.to_string() }
}

fn compare_op(op: CfOperator, n: f64, a: Option<f64>, b: Option<f64>) -> bool {
    let Some(a) = a else { return false };
    match op {
        CfOperator::Between => b.is_some_and(|b| n >= a.min(b) && n <= a.max(b)),
        CfOperator::NotBetween => b.is_some_and(|b| n < a.min(b) || n > a.max(b)),
        CfOperator::Equal => n == a,
        CfOperator::NotEqual => n != a,
        CfOperator::Greater => n > a,
        CfOperator::Less => n < a,
        CfOperator::GreaterOrEqual => n >= a,
        CfOperator::LessOrEqual => n <= a,
    }
}

pub(super) fn validate_cmd(s: &mut Session, p: &Json) -> Result<Json> {
    let d = s.doc()?;
    let at = cell_param(s, p, "cell")?.unwrap_or(d.selection.active);
    let input = str_param(p, "input").unwrap_or("");
    match check_validation(&d.wb, d.wb.active_sheet(), at, input) {
        None => Ok(json!({"ok": true})),
        Some((dv, msg)) => Ok(json!({"ok": false, "message": msg, "title": dv.error_title, "style": format!("{:?}", dv.error_style)})),
    }
}

pub(super) fn circle_invalid(s: &mut Session, _: &Json) -> Result<Json> {
    let d = s.doc()?;
    let sheet = d.wb.active_sheet();
    let Some(sh) = d.wb.sheet(sheet) else { return Err(EngineError::NoDocument) };
    let mut bad_cells = Vec::new();
    // One scan allowance for the whole command: duplicate or overlapping ranges don't multiply it.
    let mut budget = 100_000usize;
    // Cells were left unchecked because the allowance ran out: said in the result.
    let mut truncated = false;
    for dv in &sh.validations {
        for r in &dv.ranges {
            let r = sh.used_range().and_then(|u| r.intersection(&u));
            let Some(r) = r else { continue };
            truncated |= r.count() > budget as u64;
            for c in r.iter().take(budget) {
                budget -= 1;
                let text = sh.input_text(c);
                if !text.is_empty() && check_validation(&d.wb, sheet, c, &text).is_some() {
                    bad_cells.push(c.a1());
                }
            }
        }
    }
    Ok(json!({"invalid": bad_cells, "truncated": truncated}))
}

/// Names for the columns of `table` (as the Dropdown dialog offers them): the column letter, and
/// the header text after it when the first row is a header. Empty when `table` isn't a range.
pub fn table_columns(wb: &Workbook, sheet: usize, table: &str, header: bool) -> Vec<String> {
    let (sheet_name, body) = gridcraft_core::split_sheet(table.trim().trim_start_matches('='));
    let Some(r) = RangeRef::parse(&body.replace('$', "")) else { return vec![] };
    let si = match sheet_name {
        Some(n) => match (0..wb.sheets.len()).find(|&i| wb.sheet(i).is_some_and(|s| s.name.eq_ignore_ascii_case(&n))) {
            Some(i) => i,
            None => return vec![],
        },
        None => sheet,
    };
    let Some(sh) = wb.sheet(si) else { return vec![] };
    (0..r.width().min(200))
        .map(|i| {
            let col = r.start.col + i;
            let letter = gridcraft_core::col_to_letters(col);
            let head = if header { sh.value(CellRef::new(r.start.row, col)).display() } else { String::new() };
            if head.trim().is_empty() { letter } else { format!("{letter} · {}", head.trim()) }
        })
        .collect()
}
