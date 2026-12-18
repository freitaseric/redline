# Orçamento de desempenho

Todos os valores são **hipóteses pendentes de validação**. Revisar após RL-012. Primeiras medições (cena trivial, Apple M5, Chrome 159, RL-003): p95 17,7–18,0 ms no teto de 60 Hz nos dois backends; `.wasm` Brotli 3,2 MB (WebGL2) e 2,7 MB (WebGPU); memória linear 26,6 MB (WebGL2) e 43,5 MB (WebGPU). Não validam o orçamento: a cena e o hardware não são representativos. A meta p95 ≤ 16,7 ms, medida como intervalo entre quadros com vsync a 60 Hz, fica acima do limite só pela oscilação do intervalo (17,7–18,0 ms com FPS médio 60): revisar a definição da métrica na RL-012. [Relatório](benchmarks/2026-12-17-webgl2-vs-webgpu.md) Física (RL-005, um veículo raycast, Chrome 159): p95 de 0,2 ms por quadro (relógio do navegador com resolução de 0,1 ms; cena trivial); Rapier soma +0,72 MB ao `.wasm` em Brotli (3,93 MB). [Relatório](benchmarks/2026-12-17-physics-spike.md)

| Métrica | Valor inicial (hipótese, pendente de validação) |
|---------|--------------------------------------------------|
| `.wasm` comprimido (Brotli) | ≤ 10 MB |
| Download inicial total | ≤ 25 MB |
| Tempo de carregamento inicial (cache frio, 50 Mbps) | ≤ 8 s |
| Tempo até primeira interação | ≤ 10 s; boot com cache quente ≤ 3 s |
| Assets iniciais | ≤ 12 MB |
| Memória da aba | ≤ 700 MB |
| FPS (1080p) | 60 |
| Frame time | p95 ≤ 16,7 ms; p99 ≤ 25 ms |
| Simulação física por frame | ≤ 3 ms |
| Renderização por frame | ≤ 10 ms |
| Carregamento de pista (cache frio) | ≤ 10 s |
| Sessão de 30 min | sem travamento; memória cresce ≤ 5% após estabilizar |

**Hardware de referência:** a definir (D-19). O Mac de desenvolvimento (Apple M5, 16 GB) não representa o jogador médio.

## Registro obrigatório de benchmark
Salvar em `docs/benchmarks/AAAA-MM-DD-cenario.md`:

- Ambiente (dev/release, servidor, cache frio ou quente)
- Navegador e versão
- Sistema operacional
- Hardware
- Configuração gráfica (backend, resolução, qualidade, DPR)
- Versão do build (commit)
- Cenário testado
- Resultado
- Método de medição (ferramenta, duração, repetições)

## Protocolo de benchmark (RL-010)
1. Commitar o código e gerar `./web/build.sh webgl2 bench` (o script carimba o commit no painel, com `-dirty` se houver mudança não commitada).
2. Servir `dist/` em servidor local (`python3 -m http.server 8080 -d dist`) e abrir `http://localhost:8080/webgl2-bench/?bench&scenario=<nome>` (acrescentar `&cold` para cache frio).
3. Manter a aba em primeiro plano e a janela visível durante os 5 s de aquecimento e os 30 s da janela; conduzir ou não conforme o cenário. `hidden: false` não basta: com a janela encoberta o Chrome parou de desenhar por ~30 s sem marcar a aba como oculta. O registro só vale com `result.valid: true` (aba visível, sem erros e quadros cobrindo ≥ 95% da janela; o painel aplica a mesma regra e marca "INVÁLIDA"). Na linha por segundo, um salto em `t_s` mostra a parada.
4. O painel no canto superior direito mostra, a cada segundo, FPS, quadro p50/p95/p99/máx, física por quadro e memória linear do WASM; ao fim da janela, o resumo de 30 s (mesmo JSON da RL-003 a RL-005).
5. "Exportar registro" baixa um JSON (`redline-bench-record/1`) com os campos do registro obrigatório, o resumo da janela e uma linha por segundo; `window.redlineBenchRecord()` devolve o mesmo objeto. Campos listados em `manual` (versão do navegador e do SO, modelo do hardware, servidor, repetições) a página não lê com segurança e são preenchidos à mão no `.md`.
6. Salvar o `.md` (e o JSON, se útil) em `docs/benchmarks/`.

Correspondência: ambiente → `build.profile`, `environment`; navegador → `browser`; SO → `os`; hardware → `hardware`; configuração gráfica → `graphics`; versão do build → `build.commit`; cenário → `scenario`; resultado → `result`; método → `method`. O custo do painel e da coleta vai em `collection_cost` e `cost_ms`.
