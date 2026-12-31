"""Write every app icon made from renders/<app>-1024.png into the KrubOffice repositories.

    python3 packaging/logo/install.py KHIANKRUB KHITKRUB PHUTKRUB KAEKRUB KRUB_UI      (their checkouts)

Needs Pillow. The desktop's own icons are written too; run make_doc_icons.js after it for Explorer's file icons.
"""
import base64
import io
import os
import sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
DESKTOP = os.path.dirname(os.path.dirname(HERE))
APPS = ("khiankrub", "khitkrub", "phutkrub", "kaekrub")
ICO_SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)


def render(app):
    return Image.open(f"{HERE}/renders/{app}-1024.png").convert("RGBA")


def scaled(im, n):
    """`im` at n x n, resized premultiplied so the transparent corners don't darken the edge."""
    return im if im.width == n else im.convert("RGBa").resize((n, n), Image.LANCZOS).convert("RGBA")


def mac(im):
    """On Apple's icon grid: the tile fills 824 of 1024 px (it fills 496 of 512 in the render)."""
    n = round(824 * 512 / 496)
    out = Image.new("RGBA", (1024, 1024))
    out.paste(scaled(im, n), ((1024 - n) // 2,) * 2)
    return out


def png(im, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    im.save(path, optimize=True)


def ico(im, path):
    frames = [scaled(im, n) for n in ICO_SIZES]
    frames[-1].save(path, sizes=[(n, n) for n in ICO_SIZES], append_images=frames[:-1])


def svg(im, app, path):
    """An SVG that holds the 256 px picture, for the places that ask for an SVG (favicon, web pages)."""
    data = io.BytesIO()
    scaled(im, 256).save(data, "PNG", optimize=True)
    data = base64.b64encode(data.getvalue()).decode()
    note = "KrubOffice contributors, MIT OR Apache-2.0. Thai outline: Sarabun Bold, SIL OFL 1.1. Made by kruboffice-desktop packaging/logo."
    with open(path, "w", encoding="utf-8") as f:
        f.write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" role="img" aria-label="{app}"><!-- {note} -->')
        f.write(f'<image width="512" height="512" href="data:image/png;base64,{data}"/></svg>\n')


def hicolor(im, app, folder, app_id):
    for size in os.listdir(folder):
        if size == "scalable":
            svg(im, app, f"{folder}/scalable/apps/{app_id}.svg")
        else:
            png(scaled(im, int(size.split("x")[0])), f"{folder}/{size}/apps/{app_id}.png")


def main(khian, khit, phut, kae, krub_ui):
    images = {app: render(app) for app in APPS}
    for app, repo in (("khiankrub", khian), ("khitkrub", khit), ("phutkrub", phut), ("kaekrub", kae)):
        im, d = images[app], f"{repo}/assets/app-icon"
        svg(im, app, f"{d}/{app}.svg")
        png(mac(im), f"{d}/{app}-macos-1024.png")
        ico(im, f"{d}/{app}.ico")
        svg(im, app, f"{khian}/packaging/web/public/icons/{app}.svg")
        png(scaled(im, 192), f"{d}/{app}-192.png")  # the Start Center's
        png(scaled(im, 256), f"{HERE}/renders/{app}-256.png")  # for make_doc_icons.js
        png(mac(im), f"{DESKTOP}/packaging/macos/icons/{app}-macos-1024.png")
        if app != "kaekrub":
            png(scaled(im, 512), f"{d}/{app}-512.png")
            png(scaled(im, 128), f"{krub_ui}/crates/krub-icons/assets/{app}-128.png")

    # KhianKrub's older icon files keep their upstream names (wordcraft.*).
    im, d = images["khiankrub"], f"{khian}/assets/app-icon"
    svg(im, "khiankrub", f"{d}/wordcraft.svg")
    png(im, f"{d}/wordcraft-1024.png")
    png(scaled(mac(im), 512), f"{d}/wordcraft-macos-512.png")
    ico(im, f"{d}/wordcraft.ico")
    mac(im).save(f"{d}/wordcraft.icns")
    hicolor(im, "khiankrub", f"{d}/hicolor", "ai.storyteller.wordcraft")
    # KhitKrub's and PhutKrub's Linux icons; the 128 px one is also the update window's.
    hicolor(images["khitkrub"], "khitkrub", f"{khit}/assets/app-icon/hicolor", "ai.storyteller.gridcraft")
    hicolor(images["phutkrub"], "phutkrub", f"{phut}/assets/app-icon/hicolor", "ai.storyteller.deckcraft")
    # KaeKrub's program and Linux icons.
    im, d = images["kaekrub"], f"{kae}/assets/app-icon"
    mac(im).save(f"{d}/kaekrub.icns")
    hicolor(im, "kaekrub", f"{d}/hicolor", "ai.storyteller.pdfcraft")


if __name__ == "__main__":
    if len(sys.argv) != 6:
        sys.exit(__doc__)
    main(*sys.argv[1:])
