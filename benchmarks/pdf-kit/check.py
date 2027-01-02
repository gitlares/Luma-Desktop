from PIL import Image, ImageChops, ImageStat
import itertools, os, subprocess, pathlib
engines=["poppler","pdfium","mupdf","hayro"]
out=Image.new("RGB",(4*306,3*396),"white")
for j,kind in enumerate(["text","vector","scan"]):
    images={}
    for i,engine in enumerate(engines):
        path=pathlib.Path(kind+".pdf").resolve()
        data=subprocess.check_output(["./"+engine,str(path),"1","1"],env=dict(os.environ,DUMP="1"))
        pixels=data.split(b"\n",2)[2]
        assert len(pixels)==612*792*4
        img=Image.frombytes("RGBA",(612,792),pixels,"raw","RGBA" if engine=="hayro" else "BGRA").convert("RGB")
        images[engine]=img
        assert img.convert("L").getextrema()[0]<128
        out.paste(img.resize((306,396)),(306*i,396*j))
    for a,b in itertools.combinations(engines,2):
        means=ImageStat.Stat(ImageChops.difference(images[a],images[b])).mean
        print(kind,a,b,round(sum(means)/3,3))
out.save("contact.png")
