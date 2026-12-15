# Símbolos de HMI × ISA-5.1 (referência neutra)

> **Estado: material de referência, não validado.** Consolida 43 famílias de símbolos observadas em uma especificação de HMI de FPSO e as correlaciona com a ANSI/ISA-5.1. O conteúdo foi **anonimizado**: sem nomes de cliente, projeto ou fornecedor, sem números de documento, páginas ou imagens. Os mapeamentos são interpretativos e os números de tabela da ISA-5.1 (edições 2009 e 2024) **não foram conferidos contra a norma**. A legenda do projeto sempre prevalece.

O dicionário em formato legível por máquina está em [`simbolos_hmi_isa51.yaml`](simbolos_hmi_isa51.yaml).

## Como usar no PID2HMI

| Uso | Crate / Módulo |
|---|---|
| Tabelas de letras e validação ISA-5.1 | `pid-isa` |
| Ação em falha (`FailMode`: FC, FO, FL) e classificação de segurança | `pid_pipeline` (`ir.rs`) |
| Hierarquia de linhas (processo, utilidade, sinal) e grafo topológico | `pid_pipeline` (`process_graph.rs`, `stage3_layout.rs`, `stage3_topology_layout.rs`) |
| Limites de alarme e regras HMI / ASM Silver | `pid-tags`, `pid_pipeline` |
| Símbolos vetoriais 4K (Experion PKS / AVEVA PI Vision) | `pid_pipeline` (`stage5_svg.rs`) |

**Limitação importante:** estes símbolos são de **telas de HMI**, não de blocos de P&ID em DXF. O documento ajuda a definir a biblioteca de destino, mas não informa os nomes dos blocos no DXF de engenharia. Esses nomes vêm do DXF real ou da legenda do projeto.

## Convenção de nomes observada

Bibliotecas de HMI de fornecedor costumam nomear objetos como:

`<Projeto>_<Pacote>_<Tipo>_<Função>_<Referência>_<Orientação>_<Funcionalidade>_<Índice>`

O campo Referência indica a origem do símbolo: `isa`, `din`, `lib` (biblioteca de controle e indicação) ou `abb`. Sufixos recorrentes: `_isa_` (válvulas e acionadores), `_lib_` (indicação, controle e lógica) e `_sms_` (detectores de fogo e gás). Cada projeto define o seu prefixo, então o parser deve tratar o padrão como configurável.

## Grupo 1: elementos finais (S01 a S19)

| ID | Família | Letras ISA | Observação |
|---|---|---|---|
| S01 | Válvula de controle globo modulante | FCV, LCV, PCV, TCV | Atuador a diafragma, falha-fecha (FC), mostra abertura em % |
| S02 | Válvula modulante com atuador remoto | V, Z | Falha-última posição (FL) |
| S03 | Válvula on-off | XV | Atuador a pistão/cilindro |
| S04 | Válvula on-off com atuador remoto | XV | Falha-última posição (FL) |
| S05 | Válvula manual com indicação remota | HV, XV, ZSO, ZSC | Sem atuador motorizado, estado aberto/fechado monitorado |
| S06 | BDV (blowdown), 1 solenoide | BDV, XV, ZV | Falha-abre (FO) |
| S07 | SDV, 1 solenoide (variante com teste de curso parcial) | SDV, XV, ZV | Falha-fecha (FC) |
| S08 | ESDV, 2 ou 3 solenoides | ESDV, XV, ZV | Falha-fecha (FC) |
| S09 | Válvula manual de isolamento SIS | HV | Sem atuador automático |
| S10 | Válvula de dilúvio (FGS) | XV, ZV | Retenção de estado / travamento |
| S11 | Válvula solenoide (FGS) | XY, SV, ZY | Atuação direta por solenoide |
| S12 | Válvula motorizada (MOV) | MOV, XV, ZV | Atuador elétrico rotativo com «M» |
| S13 | Válvula esfera manual | HV | Linhas de flange |
| S14 | Válvula borboleta manual | HV | Disco central |
| S15 | Válvula de 3 vias on-off | XV | Atuador a pistão |
| S16 | Válvula de controle de 3 vias | FCV, TCV, V | Atuador a diafragma, % de modulação |
| S17 | Válvula de 4 vias | XV, V | Corpo direcional |
| S18 | Damper de duto | V, HSD | A letra V cobre válvula, damper e louver |
| S19 | Louver atuado | V, DYV | Lamina inclinada com atuador lateral |

## Grupo 2: acionadores e equipamentos (S20 a S25)

Segundo o material analisado, esses itens entram como elementos finais ou acionadores por **convenção de projeto**, não por símbolo de equipamento da ISA-5.1. Tratar como configurável.

| ID | Família | Letras ISA |
|---|---|---|
| S20 | Bomba centrífuga | Z |
| S21 | Motor elétrico | Z, J |
| S22 | Aquecedor elétrico | TY, TZ |
| S23 | Ventilador motorizado | Z |
| S24 | Soprador centrífugo, tipo 1 | Z |
| S25 | Soprador centrífugo, tipo 2 | Z |

## Grupo 3: instrumentação, controle e lógica (S26 a S34)

| ID | Família | Letras ISA |
|---|---|---|
| S26 | Indicador analógico (display compartilhado) | PI, TI, FI, LI, AI |
| S27 | Indicador de nível em barra (PV e PV/SP) | LI, LIC |
| S28 | Controlador PID (PV, SP, OP) | PIC, LIC, FIC, TIC |
| S29 | Totalizador diário e acumulado | QI, FQI |
| S30 | Estado discreto e indicador LED | YI, YL, XI, XL |
| S31 | Chave seletora e seletor de sinal | HS, UY, FY, PY |
| S32 | Alarme de discrepância ou desvio | DA, PDA, TDA, ZDA |
| S33 | Temporizador | KI, KT, KC |
| S34 | Intertravamento, trip, votação e bypass | I, Z, HS |

## Grupo 4: detecção de fogo e gás e alarmes (S35 a S41)

| ID | Família | Letras ISA |
|---|---|---|
| S35 | Detector pontual de gás (combustível, O2, H2, H2S) | AE, AT, AI |
| S36 | Detector de chama | BE, BT |
| S37 | Detector de gás de caminho aberto | AE, AT |
| S38 | Detector ultrassônico de vazamento | AE, AT, XE, XT |
| S39 | Detector de CO2 | AE, AT, AI |
| S40 | Botoeira manual de alarme ou parada | HS |
| S41 | Sinalizador sonoro (sirene) | XA, UA |

## Grupo 5: linhas e indicadores de alarme (S42 e S43)

- **S42, linhas:** processo principal em 3 px contínuo, utilidade ou secundária em 2 px, sinal de instrumento em 1 px tracejado. Referência: tabelas 5.3.1 e 5.3.2 da ISA-5.1 (a verificar).
- **S43, alarmes:** prioridades Emergência, Alta, Baixa e Journal; tipos HH, HI, LO, LL, DEV e BAD. Mapeiam os modificadores de alarme da tabela 4.1 (a verificar).

## Fora do escopo da ISA-5.1

O parser deve ignorar ou tratar à parte:

- Navegação e layout de tela: abas, títulos e setas.
- Elementos de operação: Duty/Standby, comandos de soft CAP, matriz de causa e efeito e seletores de controle remoto.
- Unifilar elétrico (motores, geradores, disjuntores, chaves de aterramento) em padrão DIN/IEC.

## Pendências de verificação

- [ ] Conferir numeração das tabelas 4.1 e 5.x na ISA-5.1-2009 e 2024.
- [ ] Confirmar se BDV, SDV e ESDV são códigos de norma ou prática de projeto.
- [ ] Validar letras dos detectores de fogo e gás (S35 a S39) com a legenda do projeto.
- [ ] Levantar os nomes reais dos blocos no DXF de engenharia.
