/**
 * KrubOffice feedback form — run createKrubOfficeFeedbackForm() once.
 * Creates a Google Form (Thai) + linked response Sheet in your Drive.
 */
function createKrubOfficeFeedbackForm() {
  var form = FormApp.create('KrubOffice: แจ้งปัญหา / เสนอฟีเจอร์');
  form.setDescription(
    'ขอบคุณที่ใช้ เขียนครับ คิดครับ และพูดครับ 🙏\n' +
    'ฟอร์มนี้ใช้สำหรับแจ้งปัญหา (บั๊ก) หรือเสนอฟีเจอร์ใหม่ ใช้เวลาประมาณ 2-3 นาที\n' +
    'ทุกความเห็นจะถูกอ่านและจดไว้ในรายการงานครับ'
  );
  form.setCollectEmail(false);
  form.setProgressBar(true);
  form.setConfirmationMessage(
    'ได้รับข้อมูลแล้ว ขอบคุณมากครับ 🙏\nถ้าเราต้องการข้อมูลเพิ่มเติม จะติดต่อกลับตามช่องทางที่ให้ไว้ครับ'
  );

  // ---------- ส่วนที่ 1: ข้อมูลทั่วไป ----------
  form.addCheckboxItem()
    .setTitle('เกี่ยวกับแอปไหน')
    .setHelpText('เลือกได้มากกว่าหนึ่งข้อ')
    .setChoiceValues(['เขียนครับ (เอกสาร)', 'คิดครับ (ตารางคำนวณ)', 'พูดครับ (งานนำเสนอ)', 'หน้าเริ่มต้น KrubOffice / ทั้งชุด'])
    .setRequired(true);

  form.addMultipleChoiceItem()
    .setTitle('ใช้งานบนระบบไหน')
    .setChoiceValues(['Windows', 'macOS', 'Linux', 'เว็บ (ใช้ผ่านเบราว์เซอร์)'])
    .showOtherOption(true)
    .setRequired(true);

  form.addTextItem()
    .setTitle('เวอร์ชันของแอป (ถ้าทราบ)')
    .setHelpText('ดูได้จากเมนู "เกี่ยวกับ" เช่น 0.8.1 ถ้าไม่ทราบเว้นว่างได้ครับ');

  var typeItem = form.addMultipleChoiceItem()
    .setTitle('ต้องการทำอะไร')
    .setRequired(true);

  // ---------- ส่วนที่ 2: แจ้งปัญหา ----------
  var bugPage = form.addPageBreakItem()
    .setTitle('🐞 แจ้งปัญหา')
    .setHelpText('ยิ่งเล่าละเอียด ยิ่งแก้ได้เร็วครับ');

  form.addTextItem()
    .setTitle('สรุปปัญหาสั้นๆ')
    .setHelpText('เช่น "กดวางข้อความแล้วข้อความซ้ำสองครั้ง"')
    .setRequired(true);

  form.addParagraphTextItem()
    .setTitle('เกิดอะไรขึ้น')
    .setRequired(true);

  form.addParagraphTextItem()
    .setTitle('ขั้นตอนที่ทำให้เกิดปัญหา')
    .setHelpText('เช่น 1. เปิดไฟล์ 2. เลือกข้อความ 3. กด ⌘V');

  form.addParagraphTextItem()
    .setTitle('สิ่งที่ควรจะเกิดขึ้น');

  form.addMultipleChoiceItem()
    .setTitle('เกิดบ่อยแค่ไหน')
    .setChoiceValues(['ทุกครั้ง', 'บางครั้ง', 'เกิดครั้งเดียว']);

  form.addTextItem()
    .setTitle('ลิงก์ภาพหน้าจอหรือไฟล์ตัวอย่าง (ถ้ามี)')
    .setHelpText('อัปโหลดไว้ที่ Google Drive / Google Photos แล้ววางลิงก์ (ตั้งค่าให้ทุกคนที่มีลิงก์ดูได้)');

  // ---------- ส่วนที่ 3: เสนอฟีเจอร์ ----------
  var featurePage = form.addPageBreakItem()
    .setTitle('💡 เสนอฟีเจอร์')
    .setHelpText('อยากให้แอปทำอะไรได้เพิ่ม เล่ามาได้เลยครับ');

  form.addTextItem()
    .setTitle('ชื่อฟีเจอร์สั้นๆ')
    .setRequired(true);

  form.addParagraphTextItem()
    .setTitle('อยากให้ทำงานอย่างไร')
    .setRequired(true);

  form.addParagraphTextItem()
    .setTitle('จะนำไปใช้ทำอะไร / ช่วยงานแบบไหน')
    .setHelpText('เช่น ใช้ทำหนังสือราชการ ทำเกรดนักเรียน ทำสไลด์สอน');

  form.addScaleItem()
    .setTitle('สำคัญกับคุณแค่ไหน')
    .setBounds(1, 5)
    .setLabels('มีก็ดี', 'ขาดไม่ได้');

  // ---------- ส่วนที่ 4: ติดต่อกลับ ----------
  var contactPage = form.addPageBreakItem()
    .setTitle('ติดต่อกลับ (ไม่บังคับ)')
    .setHelpText('ถ้าอยากให้เราถามข้อมูลเพิ่มหรือแจ้งเมื่อแก้เสร็จ ฝากช่องทางไว้ได้ครับ');

  form.addTextItem().setTitle('ชื่อ');
  form.addTextItem()
    .setTitle('อีเมล หรือ ชื่อ Facebook')
    .setHelpText('ใช้สำหรับติดต่อกลับเรื่องนี้เท่านั้น');

  // ---------- การข้ามส่วน ----------
  typeItem.setChoices([
    typeItem.createChoice('🐞 แจ้งปัญหา (บั๊ก)', bugPage),
    typeItem.createChoice('💡 เสนอฟีเจอร์', featurePage)
  ]);
  // จบส่วนแจ้งปัญหาแล้วข้ามไปส่วนติดต่อกลับ (ไม่ผ่านส่วนเสนอฟีเจอร์)
  featurePage.setGoToPage(contactPage);

  // ---------- เก็บคำตอบลง Google Sheet ----------
  var ss = SpreadsheetApp.create('KrubOffice: คำตอบฟอร์มฟีดแบ็ก');
  form.setDestination(FormApp.DestinationType.SPREADSHEET, ss.getId());

  Logger.log('ลิงก์สำหรับผู้ใช้: ' + form.getPublishedUrl());
  Logger.log('ลิงก์แก้ไขฟอร์ม: ' + form.getEditUrl());
  Logger.log('ชีตคำตอบ: ' + ss.getUrl());
}
