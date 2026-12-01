"""Gera os 5 mockups das telas do PID2HMI (SVG). Dados ficticios.

Uso: python docs/img/gerar_telas.py   (grava os SVGs nesta mesma pasta)
Nao ha dependencias externas.
"""
import html
import os

OUT = os.path.dirname(os.path.abspath(__file__))
W, H = 1440, 900
P = dict(bg='#EEF0F2', panel='#FFFFFF', line='#B8BEC5', text='#1B2630', text2='#475563', act='#1D4ED8',
         actbg='#E8EEFD', warn='#6B4A00', warnbg='#FFF1C2', warnline='#B58105', alarm='#9F1D12',
         alarmbg='#FDE7E4', alarmline='#C62F20', manual='#7A1C8C', manualbg='#F6E8F9', ok='#2F3B46',
         okbg='#E3E7EA', dark='#25303A', ctl='#767F88')
esc = lambda s: html.escape(str(s), quote=False)
n = lambda v: ('%g' % round(v, 1))


class S:
    def __init__(s):
        s.o = []

    def a(s, x):
        s.o.append(x)


def R(s, x, y, w, h, fill='none', stroke=None, sw=1, rx=0, dash=None):
    at = f'<rect x="{n(x)}" y="{n(y)}" width="{n(w)}" height="{n(h)}"'
    if rx:
        at += f' rx="{rx}"'
    if fill != 'none':
        at += f' fill="{fill}"'
    if stroke:
        at += f' stroke="{stroke}"' + (f' stroke-width="{n(sw)}"' if sw != 1 else '')
    if dash:
        at += f' stroke-dasharray="{dash}"'
    s.a(at + '/>')


def T(s, x, y, t, size=13, w=400, fill=None, anchor='start', mono=False):
    at = f'<text x="{n(x)}" y="{n(y)}"'
    if size != 13:
        at += f' font-size="{n(size)}"'
    if w != 400:
        at += f' font-weight="{w}"'
    if fill and fill != P['text']:
        at += f' fill="{fill}"'
    if anchor != 'start':
        at += f' text-anchor="{anchor}"'
    if mono:
        at += ' class="m"'
    s.a(at + f'>{esc(t)}</text>')


def L(s, x1, y1, x2, y2, stroke=None, sw=1, dash=None):
    at = f'<line x1="{n(x1)}" y1="{n(y1)}" x2="{n(x2)}" y2="{n(y2)}" stroke="{stroke or P["line"]}"'
    if sw != 1:
        at += f' stroke-width="{n(sw)}"'
    if dash:
        at += f' stroke-dasharray="{dash}"'
    s.a(at + '/>')


def C(s, x, y, r, fill='none', stroke=None, sw=1.5):
    s.a(f'<circle cx="{n(x)}" cy="{n(y)}" r="{n(r)}"' + (f' fill="{fill}"' if fill != 'none' else '')
        + f' stroke="{stroke or P["ok"]}" stroke-width="{n(sw)}"/>')


def chip(s, x, y, kind, label):
    m = {'ok': (P['okbg'], P['ok'], '✓'), 'warn': (P['warnbg'], P['warn'], '▲'),
         'alarm': (P['alarmbg'], P['alarm'], '✕'), 'manual': (P['manualbg'], P['manual'], '✎'),
         'act': (P['actbg'], P['act'], '●')}[kind]
    w = 34 + len(label) * 7
    R(s, x, y, w, 24, m[0], m[1], 1, 12)
    T(s, x + 10, y + 16.5, m[2] + '  ' + label, 12, 600, m[1])


def button(s, x, y, w, label, primary=False, h=36):
    if primary:
        R(s, x, y, w, h, P['act'], P['act'], 1, 6)
        T(s, x + w / 2, y + h / 2 + 5, label, 14, 600, '#FFFFFF', 'middle')
    else:
        R(s, x, y, w, h, P['panel'], P['ctl'], 1.2, 6)
        T(s, x + w / 2, y + h / 2 + 5, label, 14, 600, P['text'], 'middle')


def kbd(s, x, y, k):
    R(s, x, y, 22, 20, P['bg'], P['ctl'], 1, 4)
    T(s, x + 11, y + 14.5, k, 11, 700, P['text'], 'middle')


STEPS = ['1  Importar', '2  Revisar', '3  Mapear símbolos', '4  Exportar', '5  Relatório']


def chrome(active, title, sub, status):
    s = S()
    s.a(f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" role="img" '
        f'aria-label="{esc(title)}"><style>text{{font:13px Segoe UI,Roboto,Helvetica,Arial,sans-serif;'
        f'fill:{P["text"]}}}.m{{font-family:ui-monospace,Consolas,monospace}}</style>')
    R(s, 0, 0, W, H, P['bg'])
    R(s, 0, 0, W, 52, P['dark'])
    T(s, 24, 33, 'PID2HMI', 18, 700, '#FFFFFF')
    T(s, 112, 33, 'FPSO Topsides (exemplo)  ·  v0.1 protótipo', 13, 400, '#D5DBE0')
    R(s, W - 330, 12, 306, 28, '#37444F', '#8C98A3', 1, 6)
    T(s, W - 318, 31, 'Pesquisar tag, símbolo ou página   Ctrl+K', 12, 400, '#E4E8EB')
    R(s, 0, 52, 220, H - 82, P['panel'])
    L(s, 220, 52, 220, H - 30)
    T(s, 20, 86, 'FLUXO DE TRABALHO', 11, 700, P['text2'])
    for i, st in enumerate(STEPS):
        y = 102 + i * 46
        if i == active:
            R(s, 10, y, 200, 38, P['actbg'], P['act'], 1.5, 6)
            T(s, 24, y + 24, st, 14, 700, P['act'])
        else:
            T(s, 24, y + 24, st, 14, 400, P['text'])
    L(s, 12, 350, 208, 350)
    T(s, 20, 380, 'ATALHOS', 11, 700, P['text2'])
    for i, (k, tx) in enumerate([('A', 'Aceitar'), ('E', 'Corrigir'), ('R', 'Rejeitar'), ('J', 'Próximo'), ('K', 'Anterior')]):
        kbd(s, 20, 396 + i * 28, k)
        T(s, 50, 411 + i * 28, tx, 13, 400, P['text2'])
    R(s, 0, H - 30, W, 30, P['dark'])
    T(s, 24, H - 10, status, 12, 400, '#E4E8EB')
    T(s, W - 24, H - 10, 'MOCKUP · dados fictícios · não é saída real do programa', 12, 600, '#FFE08A', 'end')
    T(s, 248, 92, title, 22, 700)
    T(s, 248, 116, sub, 13, 400, P['text2'])
    return s


def save(s, name):
    s.a('</svg>')
    with open(os.path.join(OUT, name + '.svg'), 'w', encoding='utf-8') as f:
        f.write('\n'.join(s.o))


def tela_importar():
    s = chrome(0, 'Importar desenhos', 'Arraste DXF ou PDF. Cada página é classificada antes do processamento.',
               'Pronto · 3 arquivos na fila · nada processado ainda')
    R(s, 248, 136, 560, 170, P['panel'], P['ctl'], 1.5, 10, '6 4')
    T(s, 528, 208, 'Solte arquivos DXF ou PDF aqui', 17, 600, P['text'], 'middle')
    T(s, 528, 234, 'ou', 13, 400, P['text2'], 'middle')
    button(s, 448, 248, 160, 'Escolher arquivos')
    T(s, 528, 296, 'Formatos: DXF (ASCII) · PDF vetorial · PDF escaneado', 12, 400, P['text2'], 'middle')
    R(s, 832, 136, 360, 170, P['panel'], P['line'], 1, 10)
    T(s, 852, 164, 'Opções de processamento', 14, 700)
    opts = [('Revisão humana obrigatória para páginas raster', True),
            ('Aplicar legenda do projeto (prevalece)', True), ('Ignorar camadas de cota e título', False)]
    for i, (lab, on) in enumerate(opts):
        y = 186 + i * 34
        R(s, 852, y, 18, 18, P['act'] if on else P['panel'], P['act'] if on else P['ctl'], 1.5, 3)
        if on:
            T(s, 861, y + 14, '✓', 13, 700, '#FFFFFF', 'middle')
        T(s, 880, y + 14, lab, 12.5, 400)
    R(s, 248, 330, 944, 330, P['panel'], P['line'], 1, 10)
    T(s, 268, 360, 'Fila de importação', 15, 700)
    cols = [268, 640, 820, 940, 1060]
    for x, h in zip(cols, ['Arquivo', 'Tipo detectado', 'Páginas', 'Objetos', 'Estado']):
        T(s, x, 392, h, 12, 700, P['text2'])
    L(s, 260, 402, 1180, 402)
    rows = [('PID_FPSO_Topsides.dxf', 'DXF ASCII', '1', '3 entidades', 'ok', 'Pronto'),
            ('PID-1200-Gas-Export.pdf', 'PDF vetorial', '2', '1.482 caminhos', 'ok', 'Pronto'),
            ('PID-1310-Escaneado.pdf', 'PDF raster', '1', 'imagem 98% da página', 'warn', 'OCR + revisão')]
    for i, (a, b, c, d, k, l) in enumerate(rows):
        y = 430 + i * 62
        T(s, cols[0], y, a, 13.5, 600)
        T(s, cols[1], y, b)
        T(s, cols[2], y, c)
        T(s, cols[3], y, d, 13, 400, P['text2'])
        chip(s, cols[4], y - 17, k, l)
        L(s, 260, y + 22, 1180, y + 22)
    R(s, 268, 620, 904, 28, P['warnbg'], P['warnline'], 1, 6)
    T(s, 282, 639, '▲  PID-1310-Escaneado.pdf: precisão menor. Toda extração desta página irá para a fila de revisão.',
      12.5, 600, P['warn'])
    button(s, 1012, 684, 180, 'Processar e revisar  →', True, 44)
    button(s, 860, 684, 140, 'Limpar fila', False, 44)
    R(s, 248, 684, 590, 44, P['panel'], P['line'], 1, 8)
    T(s, 264, 711, 'Os arquivos ficam no seu computador. Nenhum dado é enviado.', 12.5, 400, P['text2'])
    save(s, '01-importar')


def tela_revisar():
    s = chrome(1, 'Revisar extrações', 'Fonte e resultado lado a lado. Revise primeiro o que tem menor confiança.',
               'Página 1 de 1 · 31 itens · 12 revisados · 3 pendentes críticos')
    R(s, 248, 136, 640, 632, P['panel'], P['line'], 1, 8)
    R(s, 262, 148, 612, 34, P['bg'], None, 1, 6)
    for i, lab in enumerate(['−', '+', 'Ajustar', 'Camadas ▾']):
        x = 270 + i * 70
        w = 60 if i < 3 else 90
        R(s, x, 152, w, 26, P['panel'], P['ctl'], 1, 5)
        T(s, x + w / 2, 170, lab, 12, 600, P['text'], 'middle')
    R(s, 550, 152, 120, 26, P['actbg'], P['act'], 1.2, 13)
    T(s, 610, 170, 'Só pendentes', 12, 600, P['act'], 'middle')
    L(s, 300, 420, 500, 420, P['ok'], 3)
    L(s, 560, 420, 840, 420, P['ok'], 3)
    C(s, 530, 420, 30, P['panel'], P['ok'], 2.5)
    T(s, 530, 426, 'FT', 15, 700, P['ok'], 'middle')
    R(s, 496, 376, 68, 88, 'none', P['act'], 2.2, 6)
    T(s, 500, 370, 'FT-101 · 0,97', 11.5, 700, P['act'])
    L(s, 530, 330, 530, 390, P['ok'], 2)
    C(s, 530, 300, 30, P['panel'], P['ok'], 2.5)
    L(s, 500, 300, 560, 300, P['ok'], 1.5)
    T(s, 530, 294, 'FIC', 14, 700, P['ok'], 'middle')
    T(s, 530, 314, '201', 12, 700, P['ok'], 'middle')
    R(s, 496, 256, 68, 88, 'none', P['warnline'], 2.2, 6, '5 4')
    T(s, 570, 262, 'FIC-201 · 0,52 ▲', 11.5, 700, P['warn'])
    C(s, 700, 500, 24, P['panel'], P['ok'], 2.5)
    T(s, 700, 505, 'PT?', 13, 700, P['ok'], 'middle')
    L(s, 700, 420, 700, 476, P['ok'], 2)
    R(s, 668, 468, 64, 64, 'none', P['alarmline'], 2.2, 6, '5 4')
    T(s, 740, 484, 'PT-3?? · 0,31 ✕', 11.5, 700, P['alarm'])
    R(s, 262, 708, 612, 48, P['bg'], None, 1, 6)
    T(s, 276, 728, 'Legenda:', 12, 700, P['text2'])
    R(s, 340, 716, 16, 16, 'none', P['act'], 2, 3)
    T(s, 362, 729, 'selecionado', 12, 400, P['text2'])
    R(s, 450, 716, 16, 16, 'none', P['warnline'], 2, 3, '4 3')
    T(s, 472, 729, 'confiança média ▲', 12, 400, P['text2'])
    R(s, 610, 716, 16, 16, 'none', P['alarmline'], 2, 3, '4 3')
    T(s, 632, 729, 'confiança baixa ✕', 12, 400, P['text2'])
    T(s, 262, 760, 'Página 1 · origem: PDF vetorial · coordenadas em pt', 11.5, 400, P['text2'])
    R(s, 912, 136, 280, 300, P['panel'], P['line'], 1, 8)
    T(s, 928, 162, 'Itens (31)', 14, 700)
    T(s, 1176, 162, 'Ordenar: confiança ↑', 11.5, 400, P['text2'], 'end')
    itens = [('PT-3??', '0,31', 'alarm', 'Baixa'), ('FIC-201', '0,52', 'warn', 'Média'), ('FT-101', '0,97', 'ok', 'Alta'),
             ('TT-105', '0,95', 'ok', 'Alta'), ('LIC-310', '0,99', 'manual', 'Editado')]
    for i, (t, c, k, l) in enumerate(itens):
        y = 180 + i * 50
        if i == 1:
            R(s, 918, y - 2, 268, 46, P['actbg'], P['act'], 1.5, 6)
        T(s, 930, y + 19, t, 14, 700, mono=True)
        T(s, 930, y + 36, 'Confiança ' + c, 11.5, 400, P['text2'])
        chip(s, 1086, y + 8, k, l)
    R(s, 912, 448, 280, 320, P['panel'], P['line'], 1, 8)
    T(s, 928, 474, 'FIC-201', 16, 700)
    chip(s, 1074, 458, 'warn', 'Média')
    T(s, 928, 500, 'Proposta', 11.5, 700, P['text2'])
    R(s, 928, 506, 248, 32, P['panel'], P['ctl'], 1.3, 5)
    T(s, 938, 527, 'FIC-201', 13.5, 600, mono=True)
    T(s, 928, 562, 'Por que esta sugestão?', 11.5, 700, P['text2'])
    motivos = ['Texto lido: "FIC 201"  (conf. 0,52)', 'Símbolo: círculo com linha  (conf. 0,81)',
               'Regra ISA-5.1: F + I + C válido  ✓']
    for i, tx in enumerate(motivos):
        T(s, 928, 582 + i * 20, '• ' + tx, 12, 400)
    T(s, 928, 654, 'Origem: página 1 · caixa 496,256–564,344', 11.5, 400, P['text2'])
    button(s, 928, 672, 70, 'Aceitar', True, 34)
    button(s, 1006, 672, 80, 'Corrigir', False, 34)
    button(s, 1094, 672, 82, 'Rejeitar', False, 34)
    T(s, 928, 728, 'A  aceita   E  corrige   R  rejeita', 11.5, 400, P['text2'])
    T(s, 928, 750, 'Toda decisão fica registrada no relatório.', 11.5, 400, P['text2'])
    R(s, 248, 780, 944, 56, P['panel'], P['line'], 1, 8)
    T(s, 266, 803, 'Progresso da revisão', 12, 700)
    R(s, 266, 812, 560, 10, P['okbg'], None, 1, 5)
    R(s, 266, 812, 217, 10, P['act'], None, 1, 5)
    T(s, 840, 822, '12 de 31 revisados (39%)', 12.5, 600)
    chip(s, 1020, 792, 'alarm', '3 críticos pendentes')
    save(s, '02-revisar')


def tela_mapear():
    s = chrome(2, 'Mapear símbolos',
               'A legenda do projeto prevalece sobre o dicionário genérico. Itens "a verificar" não são exportados sem confirmação.',
               'Dicionário: genérico ISA-5.1 + legenda do projeto · 2 itens a verificar')
    R(s, 248, 136, 700, 632, P['panel'], P['line'], 1, 8)
    for h, x in [('Símbolo', 268), ('Função ISA-5.1', 350), ('Tipo HMI', 560), ('Origem', 700), ('Estado', 830)]:
        T(s, x, 168, h, 12, 700, P['text2'])
    L(s, 260, 180, 936, 180)
    rows = [('circ', 'Instrumento de campo (FT, PT, TT)', 'Transmissor', 'Genérico', 'ok', 'Confirmado'),
            ('circbar', 'Instrumento em painel (FIC, LIC)', 'Controlador', 'Legenda', 'ok', 'Confirmado'),
            ('diamond', 'Sem significado fixo na ISA-5.1', '—', 'Legenda', 'warn', 'A verificar'),
            ('tri', 'Sem significado fixo na ISA-5.1', '—', 'Legenda', 'warn', 'A verificar'),
            ('circ2', 'Válvula de controle (FV, LV)', 'Válvula', 'Genérico', 'ok', 'Confirmado'),
            ('circm', 'Valor editado manualmente', 'Transmissor', 'Projeto', 'manual', 'Editado')]
    for i, (sym, fn, ty, org, k, l) in enumerate(rows):
        y = 214 + i * 74
        if i == 2:
            R(s, 256, y - 30, 684, 66, P['actbg'], P['act'], 1.5, 6)
        cx, cy = 290, y
        if sym.startswith('circ'):
            C(s, cx, cy, 16, P['panel'], P['ok'], 2)
        if sym == 'circbar':
            L(s, cx - 16, cy, cx + 16, cy, P['ok'], 2)
        if sym == 'diamond':
            s.a(f'<polygon points="{cx},{cy-18} {cx+18},{cy} {cx},{cy+18} {cx-18},{cy}" fill="#fff" '
                f'stroke="{P["ok"]}" stroke-width="2"/>')
        if sym == 'tri':
            s.a(f'<polygon points="{cx},{cy-18} {cx+18},{cy+16} {cx-18},{cy+16}" fill="#fff" '
                f'stroke="{P["ok"]}" stroke-width="2"/>')
        T(s, 350, y + 5, fn, 12.5, 400)
        T(s, 560, y + 5, ty, 13, 600)
        T(s, 700, y + 5, org)
        chip(s, 830, y - 12, k, l)
        L(s, 260, y + 36, 936, y + 36)
    R(s, 972, 136, 220, 632, P['panel'], P['line'], 1, 8)
    T(s, 988, 164, 'Detalhe do símbolo', 14, 700)
    s.a(f'<polygon points="1082,200 1112,236 1082,272 1052,236" fill="#fff" stroke="{P["ok"]}" stroke-width="3"/>')
    T(s, 988, 310, 'Losango (legenda do projeto)', 13, 600)
    T(s, 988, 334, 'Sem significado fixo na ISA-5.1.', 12, 400, P['text2'])
    T(s, 988, 352, 'Defina o uso neste projeto:', 12, 400, P['text2'])
    R(s, 988, 366, 188, 34, P['panel'], P['ctl'], 1.3, 5)
    T(s, 998, 388, 'Selecionar tipo HMI  ▾', 13, 400, P['text2'])
    R(s, 988, 418, 188, 60, P['warnbg'], P['warnline'], 1, 6)
    T(s, 998, 438, '▲ Não confirmado.', 12, 700, P['warn'])
    T(s, 998, 456, 'Fica fora da exportação.', 12, 400, P['warn'])
    button(s, 988, 500, 188, 'Confirmar mapeamento', True, 36)
    button(s, 988, 546, 188, 'Ver no desenho', False, 36)
    T(s, 988, 612, 'Fonte: documento do projeto', 11.5, 400, P['text2'])
    T(s, 988, 630, '(referência não validada)', 11.5, 400, P['text2'])
    save(s, '03-mapear-simbolos')


def tela_exportar():
    s = chrome(3, 'Exportar', 'Escolha os destinos. A exportação só libera sem bloqueios de validação.',
               '2 destinos selecionados · 0 bloqueios · 2 avisos')
    alvos = [('AVEVA PI Vision', 'SVG com data-tag', True), ('Rapid SCADA', '.mim', True),
             ('JointJS', 'JSON', False), ('SVG genérico', 'SVG', False)]
    for i, (a, b, on) in enumerate(alvos):
        x = 248 + i * 236
        R(s, x, 136, 220, 110, P['actbg'] if on else P['panel'], P['act'] if on else P['line'], 2 if on else 1, 10)
        R(s, x + 14, 150, 20, 20, P['act'] if on else P['panel'], P['act'] if on else P['ctl'], 1.5, 4)
        if on:
            T(s, x + 24, 165, '✓', 14, 700, '#FFFFFF', 'middle')
        T(s, x + 14, 200, a, 15, 700)
        T(s, x + 14, 222, b, 12.5, 400, P['text2'])
    R(s, 248, 262, 460, 420, P['panel'], P['line'], 1, 10)
    T(s, 268, 292, 'Verificação antes de exportar', 15, 700)
    checks = [('ok', 'Todas as tags seguem o padrão ISA-5.1', '31/31'), ('ok', 'Tags sem duplicidade', '31/31'),
              ('ok', 'Itens críticos revisados', '0 pendentes'),
              ('warn', 'Símbolos "a verificar" (ficam de fora)', '2'),
              ('warn', 'Tags sem ponto de dados (binding)', '5'),
              ('ok', 'Rastreabilidade (página e posição)', '31/31')]
    for i, (k, tx, v) in enumerate(checks):
        y = 322 + i * 52
        chip(s, 268, y - 6, k, 'OK' if k == 'ok' else 'Aviso')
        T(s, 360, y + 11, tx)
        T(s, 688, y + 11, v, 13, 700, anchor='end')
        L(s, 268, y + 30, 688, y + 30)
    T(s, 268, 660, 'Avisos não bloqueiam. Registre o motivo no relatório.', 12, 400, P['text2'])
    R(s, 732, 262, 460, 420, P['panel'], P['line'], 1, 10)
    T(s, 752, 292, 'Pré-visualização (estilo ISA-101)', 15, 700)
    R(s, 752, 308, 420, 330, '#DADEE1', None, 1, 6)
    L(s, 780, 470, 880, 470, '#7C858D', 4)
    L(s, 940, 470, 1150, 470, '#7C858D', 4)
    C(s, 910, 470, 28, '#EDEFF0', '#5E6A74', 2.5)
    T(s, 910, 475, 'FT', 14, 700, '#2B3640', 'middle')
    T(s, 910, 520, '101', 12, 600, '#2B3640', 'middle')
    R(s, 790, 340, 120, 40, '#EDEFF0', '#5E6A74', 1.5, 4)
    T(s, 850, 365, '128,4 m³/h', 13, 700, '#2B3640', 'middle')
    C(s, 1060, 380, 26, '#EDEFF0', '#5E6A74', 2.5)
    T(s, 1060, 385, 'LI', 13, 700, '#2B3640', 'middle')
    R(s, 1010, 540, 124, 38, P['alarmbg'], P['alarmline'], 2, 4)
    T(s, 1072, 564, '▲ PT-3?? ALTA', 12, 700, P['alarm'], 'middle')
    T(s, 752, 628, 'Cinza = normal · cor = anormal (valores fictícios)', 11.5, 400, P['text2'])
    button(s, 968, 704, 224, 'Exportar 2 destinos  →', True, 44)
    button(s, 820, 704, 132, 'Voltar', False, 44)
    T(s, 248, 730, 'Destino: pasta local escolhida por você', 12.5, 400, P['text2'])
    save(s, '04-exportar')


def tela_relatorio():
    s = chrome(4, 'Relatório de conferência', 'Cobertura, decisões da revisão e rastreabilidade tag → símbolo → tela.',
               'Relatório gerado a partir de 31 itens · exportável em CSV, XLSX e PDF')
    kpis = [('Tags totais', '31', ''), ('Mapeadas', '28', '90,3%'), ('Pendentes', '3', 'crítico'),
            ('Editadas à mão', '4', '')]
    for i, (a, b, c) in enumerate(kpis):
        x = 248 + i * 236
        R(s, x, 136, 220, 92, P['panel'], P['line'], 1, 10)
        T(s, x + 16, 164, a, 12.5, 700, P['text2'])
        T(s, x + 16, 206, b, 30, 700)
        if c:
            T(s, x + 204, 206, c, 13, 600, P['alarm'] if c == 'crítico' else P['text2'], 'end')
    R(s, 248, 248, 944, 490, P['panel'], P['line'], 1, 10)
    T(s, 268, 278, 'Rastreabilidade', 15, 700)
    R(s, 1030, 258, 144, 30, P['panel'], P['ctl'], 1.3, 6)
    T(s, 1102, 278, 'Exportar  ▾', 13, 600, anchor='middle')
    for x, h in [(268, 'Tag'), (380, 'Símbolo'), (520, 'Origem'), (660, 'Conf.'), (740, 'Decisão'), (900, 'Revisor / data')]:
        T(s, x, 320, h, 12, 700, P['text2'])
    L(s, 260, 332, 1180, 332)
    rows = [('FT-101', 'Círculo · campo', 'DXF · handle 2F', '0,97', 'ok', 'Aceito', 'M. Silva · 01/12'),
            ('FIC-201', 'Círculo · painel', 'PDF vetorial · p1', '0,52', 'manual', 'Corrigido', 'M. Silva · 01/12'),
            ('TT-105', 'Círculo · campo', 'PDF vetorial · p1', '0,95', 'ok', 'Aceito', 'M. Silva · 01/12'),
            ('LIC-310', 'Círculo · painel', 'PDF raster · p1', '0,64', 'warn', 'Pendente', '—'),
            ('PT-3??', 'Círculo · campo', 'PDF raster · p1', '0,31', 'alarm', 'Rejeitado', 'M. Silva · 01/12')]
    for i, (t, sy, o, c, k, d, r) in enumerate(rows):
        y = 366 + i * 62
        T(s, 268, y, t, 13.5, 700, mono=True)
        T(s, 380, y, sy)
        T(s, 520, y, o)
        T(s, 660, y, c, 13, 600)
        chip(s, 740, y - 17, k, d)
        T(s, 900, y, r, 13, 400, P['text2'])
        L(s, 260, y + 22, 1180, y + 22)
    T(s, 268, 700, 'Nomes e datas fictícios. Cada linha liga a tag à posição no arquivo de origem.', 12, 400, P['text2'])
    save(s, '05-relatorio')


if __name__ == '__main__':
    for f in (tela_importar, tela_revisar, tela_mapear, tela_exportar, tela_relatorio):
        f()
