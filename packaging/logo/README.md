# App logos

The Thai letter on each app's icon (ข ค พ ก) is a real 3D picture: a gold glass letter lying on a tile in the app's
colour, rendered in Blender.

| File | What it is |
|---|---|
| `outlines/<app>.svg` | the flat drawing: the tile's colours and the letter's outline |
| `glass.py` | makes the glass letter from the outline and renders it |
| `renders/<app>-1024.png` | the finished pictures; every icon is made from these |
| `install.py` | writes every icon file into the apps' repositories, krub-ui and this one |

To change the look (Python 3.13; about two minutes per app on 4 cores):

```sh
pip install bpy pillow scikit-image scipy
SHAPE=bold python packaging/logo/glass.py khiankrub packaging/logo/renders/khiankrub-1024.png 1024 64 gold
python packaging/logo/install.py KHIANKRUB KHITKRUB PHUTKRUB KAEKRUB KRUB_UI   # paths of the checkouts
node packaging/windows/doc-icons/make_doc_icons.js                            # Explorer's file icons
```

Then commit in each repository, and update the pinned krub-ui revision in the apps that show the logo from it.
