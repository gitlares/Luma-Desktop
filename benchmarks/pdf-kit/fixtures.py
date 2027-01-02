"""Generate local-only fixtures with ReportLab 5.2 and Pillow 13."""
from reportlab.pdfgen.canvas import Canvas
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.lib.utils import ImageReader
from PIL import Image, ImageDraw
import io, random

pdfmetrics.registerFont(TTFont("Vera", "Vera.ttf"))
rng = random.Random(20270102)
for kind in ["text", "vector", "scan"]:
    doc = Canvas(kind+".pdf", pagesize=(612,792), invariant=1, pageCompression=1)
    for page in range(10):
        if kind == "scan":
            img = Image.new("RGB", (1530,1980), (246,245,239))
            draw = ImageDraw.Draw(img)
            for i in range(54):
                draw.text((120,120+32*i),f"{page+1} / {i+1}  Luma Desktop   Numeric sample   2027   Print test   84.95   00.29",fill="#252345",font_size=22)
            for i in range(22000):
                draw.point((rng.randrange(1530),rng.randrange(1980)),fill="#918575")
            buf = io.BytesIO()
            img.save(buf,"JPEG",quality=80)
            doc.drawImage(ImageReader(io.BytesIO(buf.getvalue())),0,0,612,792)
        else:
            doc.setFont("Vera",17)
            doc.drawString(40,738,f"Luma    ·    Página {page+1}    ·    Águila y acción")
            if kind == "text":
                doc.setFont("Vera",10)
                for i in range(48):
                    doc.drawString(40,710-14*i,f"{i+1:02}  Información de prueba. El niño leyó la edición número {page+1}.  123,45 €   —   Αθήνα")
            else:
                for i in range(1200):
                    doc.setFillColorRGB(rng.random(),rng.random(),rng.random(),alpha=.6)
                    doc.circle(rng.uniform(60,552),rng.uniform(65,685),rng.uniform(2,19),stroke=0,fill=1)
        doc.showPage()
    doc.save()
