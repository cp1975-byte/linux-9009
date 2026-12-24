"""Draws packaging/linux909.png (256 x 256 menu icon) in the panel's colours.
usage: python3 -I tools/make_icon.py OUT.png FONT.ttf"""
import sys
from PIL import Image, ImageDraw, ImageFont

out, font = sys.argv[1], sys.argv[2]
S = 4 * 256
im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(im)
d.rounded_rectangle((16, 16, S - 16, S - 16), 120, fill=(226, 227, 221))
d.rectangle((16, 150, 100, S - 150), fill=(150, 150, 116))
d.rectangle((S - 100, 150, S - 16, S - 150), fill=(105, 105, 80))
d.rounded_rectangle((16, 16, S - 16, S - 16), 120, outline=(40, 40, 40), width=14)
f1 = ImageFont.truetype(font, 150)
f2 = ImageFont.truetype(font, 400)
d.text((S / 2, 230), "LINUX", font=f1, fill=(240, 122, 52), anchor="mm")
d.text((S / 2, 500), "909", font=f2, fill=(78, 86, 85), anchor="mm")
# four step keys, two lit
for i in range(4):
    x = 170 + i * 180
    d.rounded_rectangle((x, 730, x + 140, 880), 14, fill=(196, 190, 176), outline=(60, 60, 60), width=8)
    d.rectangle((x + 45, 760, x + 95, 785), fill=(235, 30, 30) if i in (0, 2) else (60, 50, 50))
im.resize((256, 256), Image.LANCZOS).save(out)
