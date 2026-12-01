from pathlib import Path
import json, hashlib
from PIL import Image, ImageDraw, ImageFont
import matplotlib.font_manager as fm
ROOT = Path(__file__).resolve().parent
PAGES = json.loads((ROOT / 'screens.json').read_text(encoding='utf-8'))
REG = fm.findfont('DejaVu Sans')
BOLD = fm.findfont('DejaVu Sans:weight=bold')
def font(n, bold=False): return ImageFont.truetype(BOLD if bold else REG, n)
def render(key, locale, dark):
    pt = locale == 'pt-BR'
    def tr(en, br): return br if pt else en
    C = dict(bg='#101923', panel='#192632', side='#0c1720', ink='#e5edf3', muted='#a5b8c6', line='#314453', accent='#7cdbc0', soft='#25433e', btn='#143128') if dark else dict(bg='#f2f6f9', panel='#ffffff', side='#102636', ink='#1c3445', muted='#5c7080', line='#dbe5ed', accent='#18776b', soft='#e6f4ee', btn='#ffffff')
    image = Image.new('RGB', (1440, 960), C['bg']); d = ImageDraw.Draw(image)
    def box(x,y,w,h,fill=None,r=10): d.rounded_rectangle((x,y,x+w,y+h),radius=r,fill=fill or C['panel'],outline=C['line'])
    def txt(x,y,s,n=14,b=False,c=None): d.text((x,y),s,font=font(n,b),fill=c or C['ink'])
    def button(x,y,s,primary=False,w=None):
        width=w or int(d.textlength(s,font=font(13,True)))+32
        box(x,y,width,42,C['accent'] if primary else C['panel'],7); txt(x+16,y+12,s,13,True,C['btn'] if primary else None)
    def panel(x,y,w,h,title): box(x,y,w,h);txt(x+22,y+21,title,17,True)
    def banner(x,y,s,w=1076): box(x,y,w,50,C['soft'],7);txt(x+15,y+17,s,12)
    def table(x,y,w,rows,headers):
        offsets=[0,245,475,645]
        for i,h in enumerate(headers): txt(x+offsets[i]+12,y+10,h,10,True,C['muted'])
        for n,row in enumerate(rows):
            yy=y+40+n*52;d.line((x,yy,x+w,yy),fill=C['line'])
            for i,s in enumerate(row):
                if i==3: box(x+offsets[i]+6,yy+11,132,28,C['soft'],5)
                txt(x+offsets[i]+12,yy+17,s,11,i==0,C['accent'] if i in (0,3) else None)
    def diagram(x,y,w,h):
        box(x,y,w,h,C['bg'],7)
        for xx in range(x+10,x+w,20):
            for yy in range(y+10,y+h,20): d.point((xx,yy),fill=C['line'])
        cy=y+h//2; d.line((x+44,cy,x+w-44,cy),fill=C['muted'],width=3)
        for j,(tag,label,unit) in enumerate([('LIT-9001-17','LIT','mm'),('FIT-9001-04','FIT','m3/h'),('PIT-9001-41','PIT','barg')]):
            cx=x+110+j*(w-220)//2
            d.ellipse((cx-29,cy-29,cx+29,cy+29),fill=C['panel'],outline=C['accent'] if j==0 else C['muted'],width=3)
            txt(cx-14,cy-8,label,12,True);txt(cx-52,cy-60,tag,11,True);txt(cx-20,cy+45,unit,11,c=C['muted'])
    d.rectangle((0,0,234,960),fill=C['side']);box(24,29,40,42,'#7cdbc0');txt(36,36,'P',24,True,'#123027');txt(77,32,'PID2HMI',20,True,'#edf5f8');txt(78,60,'ICED / DESKTOP',9,c='#b6c8d4')
    txt(24,113,tr('ENGINEERING WORKSPACE','ESPAÇO DE ENGENHARIA'),9,True,'#a2b9c9')
    for i,(k,en,br) in enumerate(PAGES):
        yy=149+i*45
        if k==key:box(13,yy-7,207,39,'#254940',7)
        txt(25,yy,str(i+1).zfill(2),10,c='#9bb4c4');txt(54,yy-2,tr(en,br),12,k==key,'#b3f2dc' if k==key else '#d3e2ec')
    txt(24,870,tr('SYNTHETIC EXAMPLE','EXEMPLO SINTÉTICO'),10,True,'#9bdec9');txt(24,902,'v0.1 · Iced reference',10,c='#a3bac7')
    d.rectangle((234,0,1440,77),fill=C['panel']);d.line((234,77,1440,77),fill=C['line']);title=next(tr(en,br) for k,en,br in PAGES if k==key)
    txt(270,30,'Workspace / '+title,12,c=C['muted']);button(1161,18,locale,w=90);button(1265,18,tr('Dark','Escuro') if dark else tr('Light','Claro'),w=115)
    txt(270,107,'PID2HMI / '+tr('DRAWING TO OPERATIONS','DO DESENHO À OPERAÇÃO'),10,True,C['muted']);txt(270,130,title,30,True);txt(270,180,tr('Engineering intent, preserved through human review.','Intenção de engenharia preservada pela revisão humana.'),13,c=C['muted']);box(1240,126,150,29,C['soft'],5);txt(1255,135,'MOCKUP · DEMO',10,True,C['accent'])
    rows=[['LIT-9001-17','LI-9001-17','mm',tr('Pending','Pendente')],['FIT-9001-04','FIC-9001-04','m3/h',tr('Accepted','Aceito')],['PIT-9001-41','PI-9001-41','barg',tr('Pending','Pendente')]]
    headers=['TAG','FUNCTION TAG',tr('UNIT','UNIDADE'),'STATUS']
    if key in ['overview','quality']:
        metrics=[(tr('Instruments','Instrumentos'),'3',tr('Current project','Projeto atual')),(tr('Accepted','Aceitos'),'1',tr('Human review','Revisão humana')),(tr('Pending','Pendentes'),'2',tr('Decision required','Decisão necessária')),(tr('Unmapped symbols','Símbolos sem vínculo'),'3',tr('Catalog integration pending','Integração ao catálogo pendente'))]
        for j,(label,num,sub) in enumerate(metrics):
            xx=270+j*286;box(xx,224,269,138);txt(xx+20,242,label,12,c=C['muted']);txt(xx+20,272,num,34,True);txt(xx+20,327,sub,10,c=C['muted'])
        if key=='overview':
            box(270,387,1126,190,C['soft']);txt(297,412,tr('Your next step','Seu próximo passo'),12,True,C['accent']);txt(297,449,tr('From source tags to reviewed HMI models.','Da tag de origem ao modelo HMI revisado.'),24,True);button(297,505,tr('Open review workspace','Abrir área de revisão'),True)
            panel(270,602,548,247,tr('Conversion workflow','Fluxo de conversão'));panel(840,602,556,247,tr('Project health','Qualidade do projeto'))
            for j,s in enumerate([tr('1. Import source drawing','1. Importar desenho'),tr('2. Review instrument candidates','2. Revisar candidatos a instrumentos'),tr('3. Apply explicit mappings','3. Aplicar vínculos explícitos'),tr('4. Save the reviewed model','4. Salvar o modelo revisado')]):txt(292,654+j*42,s,13)
            txt(864,658,tr('Source: synthetic engineering dataset.','Origem: conjunto sintético de engenharia.'),13);txt(864,701,tr('No production documents are bundled.','Nenhum documento de produção incluído.'),12,c=C['muted']);button(864,771,tr('View quality report','Ver relatório de qualidade'))
        else:
            panel(270,389,1126,440,tr('Quality gates','Critérios de qualidade'))
            checks=[tr('PASS · UTF-8 input and supported DXF entities','OK · Entrada UTF-8 e entidades DXF suportadas'),tr('PASS · Explicit Function Tag mapping','OK · Vínculo explícito de Function Tag'),tr('PENDING · Human decisions for two instruments','PENDENTE · Revisão humana de dois instrumentos'),tr('NOT EVALUATED · ISA semantic validation','NÃO AVALIADO · Validação semântica ISA'),tr('NOT EVALUATED · Target platform compatibility','NÃO AVALIADO · Compatibilidade da plataforma de destino')]
            for j,s in enumerate(checks):txt(297,451+j*64,s,14)
    elif key=='review':
        panel(270,225,772,360,tr('Model canvas — proposed','Canvas do modelo — proposta'));diagram(290,280,732,283);panel(1062,225,334,608,tr('Instrument inspector','Inspetor de instrumento'));txt(1085,283,'LIT-9001-17',21,True)
        for j,(k,v) in enumerate([(tr('HMI function','Função HMI'),'LI-9001-17'),(tr('Engineering unit','Unidade de engenharia'),'mm'),(tr('Source layer','Camada de origem'),'INSTRUMENTS')]):txt(1086,337+j*73,k,11,c=C['muted']);txt(1086,361+j*73,v,14)
        button(1085,589,tr('Accept instrument','Aceitar instrumento'),True,285);button(1085,643,tr('Reject instrument','Rejeitar instrumento'),w=285);button(1085,697,tr('Return to pending','Voltar para pendente'),w=285)
        panel(270,606,772,230,tr('Instrument list','Lista de instrumentos'));table(281,654,746,[r[:3] for r in rows],headers[:3])
    elif key=='projects':
        panel(270,225,1126,360,tr('Current project','Projeto atual'));txt(295,292,tr('Project name','Nome do projeto'),12,c=C['muted']);box(294,322,1076,48,C['bg'],6);txt(310,337,'DEMO · Flocculant dosing',14);button(294,405,tr('Open project','Abrir projeto'),True);button(464,405,tr('Import another source','Importar outra origem'));txt(295,495,tr('One project in memory. Save JSON before replacing it.','Um projeto em memória. Salve o JSON antes de substituí-lo.'),13,c=C['muted']);banner(294,640,tr('Project restore / management is a design proposal.','Restauração / gerenciamento de projetos é proposta de design.'))
    elif key=='import':
        panel(270,225,700,535,tr('Import local DXF','Importar DXF local'));panel(992,225,404,535,tr('Supported input','Entrada suportada'));box(295,290,648,236,C['bg']);txt(471,334,'DXF',40,True,C['accent']);txt(365,402,tr('Choose an engineering drawing','Selecione um desenho de engenharia'),16);button(454,454,tr('Choose file…','Selecionar arquivo…'),True);banner(295,559,tr('Local processing · no upload server','Processamento local · sem servidor de upload'),648);txt(295,643,tr('Replace current project only after confirmation.','Substitua o projeto atual somente após confirmação.'),13,c=C['muted'])
        for j,s in enumerate(['TEXT / MTEXT / ATTRIB',tr('UTF-8 ASCII · up to 2 MB','ASCII UTF-8 · até 2 MB'),tr('BLOCKS not supported','BLOCKS não suportado'),tr('PDF / OCR: pending','PDF / OCR: pendente')]):txt(1017,296+j*65,s,14)
    elif key=='registry':
        panel(270,225,1126,552,tr('Explicit HMI mappings','Vínculos HMI explícitos'));button(294,282,tr('Load registry CSV…','Carregar CSV do registro…'),True);txt(295,345,tr('Identity = tag + HMI function + unit','Identidade = tag + função HMI + unidade'),13,c=C['muted']);table(294,389,1078,rows+[['PIT-9001-41','PK-9001-41','bar/min',tr('Active','Ativo')]],headers);banner(294,682,tr('Future and struck rows are excluded. No heuristic fallback.','Registros futuros e tachados são excluídos. Sem heurística de reserva.'))
    elif key=='units':
        panel(270,225,1126,552,tr('Engineering unit catalog','Catálogo de unidades de engenharia'));button(294,282,tr('Replace catalog JSON…','Substituir catálogo JSON…'));table(294,350,1078,[['barg','bar g',tr('Gauge pressure','Pressão manométrica')],['bar','—',tr('Reference unspecified','Referência não especificada')],['m3/h','m3/hr · m³/h',tr('Volume flow','Vazão volumétrica')],['degC','°C',tr('Temperature','Temperatura')]],['CANONICAL','ALIASES',tr('DESCRIPTION','DESCRIÇÃO')]);banner(294,657,tr('Label aliases only · no value conversion · bar ≠ barg','Somente aliases de rótulos · sem conversão de valores · bar ≠ barg'))
    elif key=='symbols':
        panel(270,225,1126,480,tr('Illustrative symbols — integration pending','Símbolos ilustrativos — integração pendente'))
        for j,label in enumerate([tr('Field instrument','Instrumento de campo'),tr('Panel instrument','Instrumento de painel'),tr('Logic function','Função lógica'),tr('Display block','Bloco de exibição')]):
            xx=295+j*270;box(xx,291,245,273,C['bg']);cx=xx+122;cy=385
            if j<2:
                d.ellipse((cx-42,cy-42,cx+42,cy+42),outline=C['muted'],width=3)
                if j==1:d.line((cx-42,cy,cx+42,cy),fill=C['muted'],width=3)
            elif j==2:d.polygon([(cx,cy-48),(cx+48,cy),(cx,cy+48),(cx-48,cy)],outline=C['muted'],width=3)
            else:d.rectangle((cx-42,cy-36,cx+42,cy+36),outline=C['muted'],width=3)
            txt(xx+18,476,label,12,True)
        banner(294,607,tr('Not a certified ISA-5.1 symbol library.','Não é uma biblioteca de símbolos ISA-5.1 certificada.'))
    elif key=='mapping':
        panel(270,225,1126,552,tr('Enrichment preview','Prévia de enriquecimento'));table(294,294,1078,rows+[['PIT-9001-41','PK-9001-41','bar/min',tr('Multiple','Múltiplo')]],headers);txt(296,571,'□  '+tr('Expand multiple function / unit pairs into separate records','Expandir múltiplos pares função / unidade em registros separados'),14);button(295,627,tr('Prepare mapping preview','Preparar prévia de vínculos'),True);banner(294,695,tr('Changed mappings return to pending review. Confirmation required.','Vínculos alterados voltam para revisão pendente. Confirmação obrigatória.'))
    elif key=='preview':
        banner(270,225,tr('Proposed graphical canvas · not implemented in the current Iced app','Proposta de canvas gráfico · não implementado no app Iced atual'),1126);panel(270,298,1126,528,tr('Schematic model — not source P&ID overlay','Modelo esquemático — não é sobreposição ao P&ID'));diagram(294,357,1078,432)
    elif key=='export':
        panel(270,225,660,450,tr('Save reviewed model','Salvar modelo revisado'));txt(295,300,'☑  '+tr('Accepted instruments only','Somente instrumentos aceitos'),15);button(295,362,tr('Save project JSON…','Salvar JSON do projeto…'),True);txt(295,451,tr('Desktop DTO only. No target deployment files.','Somente DTO desktop. Sem arquivos de implantação.'),13,c=C['muted']);panel(952,225,444,450,tr('Target exporters','Exportadores de destino'))
        for j,s in enumerate(['PI Vision','JointJS','Rapid SCADA','SVG']):txt(977,298+j*72,s,15,True);txt(1183,301+j*72,tr('Not connected','Não conectado'),11,c=C['muted'])
    elif key=='activity':
        panel(270,225,1126,500,tr('Session activity — synthetic example','Atividade da sessão — exemplo sintético'))
        for j,s in enumerate([tr('DXF project replacement confirmed','Substituição do projeto DXF confirmada'),tr('HMI registry loaded','Registro HMI carregado'),tr('Explicit mappings applied','Vínculos explícitos aplicados'),tr('FIT-9001-04 accepted','FIT-9001-04 aceito')]):
            txt(298,302+j*70,f'{j+1:02d}',11,c=C['accent']);txt(341,298+j*70,s,15);d.line((294,340+j*70,1372,340+j*70),fill=C['line'])
        banner(294,635,tr('Session log only. Not a persistent, authenticated audit trail.','Somente registro da sessão. Não é auditoria persistente e autenticada.'))
    elif key=='settings':
        panel(270,225,1126,520,tr('Appearance & language','Aparência e idioma'));txt(295,298,tr('Interface language','Idioma da interface'),14);button(610,284,'English (en-US)',not pt,205);button(832,284,'Português (pt-BR)',pt,235);txt(295,372,tr('Color theme','Tema de cores'),14);button(610,358,tr('Light','Claro'),not dark,205);button(832,358,tr('Dark','Escuro'),dark,235);banner(294,449,tr('Session preferences · persistence not implemented','Preferências da sessão · persistência não implementada'));txt(296,542,tr('Local files only · no telemetry · no live plant connection','Somente arquivos locais · sem telemetria · sem conexão com a planta'),14);txt(296,594,tr('Keyboard and accessibility behavior require runtime validation.','Comportamento de teclado e acessibilidade exige validação em execução.'),13,c=C['muted'])
    d.line((270,890,1396,890),fill=C['line']);txt(270,909,tr('DESIGN REFERENCE · SYNTHETIC DATA · NOT AN ICED RUNTIME SCREENSHOT','REFERÊNCIA VISUAL · DADOS SINTÉTICOS · NÃO É CAPTURA DE EXECUÇÃO ICED'),10,True,C['muted']);txt(270,935,f'PID2HMI / {locale} / {"dark" if dark else "light"} / {key} / regenerated',9,c=C['muted'])
    return image

def main():
    manifest={'kind':'regenerated-design-reference-not-runtime-screenshot','screens':13,'format':'PNG','compression':'lossless','dimensions':[1440,960],'files':[]}
    for locale in ['en-US','pt-BR']:
        for theme in ['light','dark']:
            out=ROOT/'png'/locale/theme;out.mkdir(parents=True,exist_ok=True)
            for key,_,_ in PAGES:
                file=out/(key+'.png');render(key,locale,theme=='dark').save(file,format='PNG',optimize=True)
                with Image.open(file) as im: assert im.size==(1440,960) and im.mode=='RGB' and im.format=='PNG';im.verify()
                manifest['files'].append({'path':str(file.relative_to(ROOT)),'sha256':hashlib.sha256(file.read_bytes()).hexdigest()})
    sheet=Image.new('RGB',(1376,1695),'#eaf0f4');draw=ImageDraw.Draw(sheet)
    for i,(key,en,_) in enumerate(PAGES):
        with Image.open(ROOT/'png/en-US/light'/(key+'.png')) as original:
            thumb=original.resize((432,288),Image.Resampling.LANCZOS)
        x=20+(i%3)*452;y=20+(i//3)*328;sheet.paste(thumb,(x,y));draw.text((x+3,y+293),f'{i+1:02d} · {en}',font=font(13,True),fill='#233d4d')
    sheet.save(ROOT/'contact-sheet.png',optimize=True)
    (ROOT/'manifest.json').write_text(json.dumps(manifest,indent=2),encoding='utf-8')

if __name__=='__main__':main()
