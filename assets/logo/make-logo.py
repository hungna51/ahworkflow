from PIL import Image, ImageDraw, ImageChops
import numpy as np
src = Image.open("logo-source.webp").convert("L")
a = np.asarray(src).astype(float)
# chỉ lấy vùng bên trong tấm nền, bỏ viền, bóng và mũi tên bên phải
mask = np.zeros_like(a); mask[180:800, 150:594] = 1
alpha = np.clip((200 - a) / 200 * 255 * 1.25, 0, 255) * mask   # đen -> đục, trắng/xám nhạt -> trong
alpha = alpha.astype(np.uint8)
# xóa đoạn mũi tên nối vào góc trên-phải ô cuối chữ H rồi ghép lại góc bo tròn từ ô trên cùng
alpha[550:620, 560:594] = 0
alpha[620:655, 560:594] = alpha[295:330, 560:594]
bbox = Image.fromarray(alpha).point(lambda v: 255 if v > 40 else 0).getbbox()
print("bbox", bbox)
glyph = alpha_img = Image.fromarray(alpha).crop(bbox)

def mark(color, size=1024, fill=0.74):
    w, h = glyph.size
    s = size * fill / max(w, h)
    g = glyph.resize((round(w*s), round(h*s)), Image.LANCZOS)
    out = Image.new("RGBA", (size, size), (0,0,0,0))
    layer = Image.new("RGBA", g.size, color + (255,))
    layer.putalpha(g)
    out.alpha_composite(layer, ((size-g.width)//2, (size-g.height)//2))
    return out

mark((17,17,17), fill=0.9).save("logo-mark-dark.png")     # chữ đen, nền trong suốt (cho nền sáng)
mark((245,245,245), fill=0.9).save("logo-mark-light.png") # chữ trắng, nền trong suốt (cho nền tối)

def tile(bg, fg, size=1024, radius=0.225, fill=0.88):
    S = size*4
    m = Image.new("L", (S, S), 0)
    ImageDraw.Draw(m).rounded_rectangle((0,0,S-1,S-1), radius=int(S*radius), fill=255)
    m = m.resize((size, size), Image.LANCZOS)
    t = Image.new("RGBA", (size, size), bg + (255,)); t.putalpha(m)
    t.alpha_composite(mark(fg, size, fill)); return t

icon_light = tile((255,255,255), (17,17,17))
icon_dark  = tile((20,20,22), (245,245,245))
icon_light.save("app-icon-light.png"); icon_dark.save("app-icon-dark.png")
icon_light.save("app-icon.ico", sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
# bản xem thử
sheet = Image.new("RGBA", (2048, 1024), (255,255,255,255))
sheet.paste(Image.new("RGBA",(1024,1024),(24,24,27,255)),(1024,0))
sheet.alpha_composite(mark((17,17,17)), (0,0)); sheet.alpha_composite(mark((245,245,245)), (1024,0))
sheet.convert("RGB").resize((1024,512)).save("preview-marks.png")
row = Image.new("RGBA",(1100,300),(200,200,205,255))
x=20
for im,sz in ((icon_light,256),(icon_dark,256),(icon_light,64),(icon_light,32),(icon_light,16)):
    row.alpha_composite(im.resize((sz,sz),Image.LANCZOS),(x,20)); x+=sz+20
row.convert("RGB").save("preview-icons.png")
