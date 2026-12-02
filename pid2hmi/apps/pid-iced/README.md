# P&Id2HMI Desktop — Iced (regenerado)

Pacote regenerado em 2026-12-01 a partir do histórico da conversa. Não é uma reprodução byte a byte do ZIP anterior. Código-fonte não compilado, não executado, testes Rust não executados. Sem binário ou Cargo.lock validado.

## Instalar

Extraia na raiz do repositório celloweb-ai/pid2hmi, mantendo os crates existentes. O app fica em pid2hmi/apps/pid-iced e depende dos crates locais pid-dxf/pid-isa. Este pacote não inclui o repositório completo.

```sh
cd pid2hmi/apps/pid-iced
cargo fmt --all
cargo test --bin pid-iced
cargo run --release
```

Workspace isolado do workspace nativo; não modifica members nem pid-gui legado. Iced 0.14/rfd 0.15: validar compatibilidade das APIs e requisitos de janela, GPU e diálogos no sistema operacional. Gerar e versionar Cargo.lock após resolver e validar dependências. CI do workspace nativo não inclui automaticamente este app.

## Fluxos implementados em fonte

13 destinos: Visão geral, Projetos, Importar, Revisão, Registro HMI, Unidades, Símbolos, Mapeamento, Prévia, Exportar, Qualidade, Atividade, Configurações. Idiomas en-US/pt-BR e temas light/dark. Leitura de DXF por pid-dxf + pid-isa, deduplicação por full_code, fonte com layer/handle/posição, revisão aceita/rejeitada/pendente, registro CSV, catálogo JSON, prévia confirmável de mapeamento e salvamento do DTO desktop em JSON.

Symbols é informativa; Preview usa tabela, não canvas. Quality tem contadores, não validação semântica. Sem restore JSON, persistência de idioma/tema, undo, editor de símbolos ou exportadores HMI conectados. JSON desktop não é PidModel do CLI nem JSON da entrega Leptos. Sem conversão automática. Registro, catálogo e histórico não entram no JSON; guardar origens separadamente. Histórico em memória preserva idioma em que cada evento foi criado.

## Exemplo sintético

1. Importar examples/minimal.dxf. Confirme a substituição do projeto.
2. Carregar examples/registry.csv no Registro HMI.
3. Ver Mapeamento: FIT tem vínculo único, PIT tem dois pares distintos e LIT tem linha futura excluída.
4. Por padrão PIT continua sem vínculo. Marcar expansão produz dois registros PIT.
5. Preparar e confirmar a prévia. Vínculos preenchidos voltam para pendente.
6. Revisar registros e exportar JSON. Por padrão somente aceitos são salvos.

## Contratos de dados e salvaguardas

DXF UTF-8 ASCII até 2 MB, máximo 2000 tags únicas. Rejeita binário, NUL e seção BLOCKS, mesmo vazia. Sem resolução de INSERT/blocos; texto TEXT/MTEXT/ATTRIB vira candidato sintático, sem validação semântica ISA. Fonte registra primeira ocorrência por tag, não todas as ocorrências/spans. Nenhuma função HMI ou unidade é inferida da geometria/tag.

CSV exige: tag_no_norm,function_tag_norm,unit_canonical,description,status. Até 10000 linhas e 2 MB. Tag e função normalizadas por pid-isa::parse_tag/full_code. Active/Ativo aplica; Struck/Tachado / Excluído e Future/Future Scope/Future Scope (Tachado) permanecem visíveis mas não aplicam. Pares função/unidade idênticos colapsam na consulta. Sem fallback heurístico. Múltiplos pares só expandem explicitamente. Vínculos existentes são preservados. Esta implementação desktop usa DTO próprio; ainda não usa diretamente TagRegistry nativo.

Catálogo JSON: objeto units com canonical/aliases. Entre 1 e 1000 unidades; rótulos/aliases não vazios e globalmente únicos. Matching sensível a caixa, com trim de entrada, sem conversão numérica. bar e barg distintos; vazio significa não especificado. Catálogo starter ilustrativo (11 unidades), não referência normativa. Substituir catálogo limpa o registro carregado e não revalida vínculos existentes.

Leitura e salvamento via diálogos assíncronos. Parsing/enriquecimento no update, thread de UI; não é worker, sem benchmark ou tabela virtualizada. File read assíncrono ainda lê o arquivo inteiro; limite de metadados e verificação posterior não são garantia de limite rígido de alocação. Falha de importação preserva projeto. Prévia exige confirmar/cancelar; novas cargas ficam bloqueadas enquanto há prévia. Sem auditoria persistente/autenticação/telemetria/controle ao vivo. Não usar em planta sem validação independente.

## Remover Leptos local

Pare trunk, salve suas exportações e remova somente pid2hmi/apps/pid-web e os instaladores dos antigos add-ons, se presentes. Não remova crates ou Cargo.toml raiz. Este ZIP não apaga arquivos automaticamente nem publica no GitHub.

## Verificação desta entrega

ZIP/CRC, JSON de exemplo e presença dos arquivos conferidos. Quatro testes Rust fornecidos, não executados. Compilação, renderização, integração de destino, desempenho e acessibilidade pendentes.
