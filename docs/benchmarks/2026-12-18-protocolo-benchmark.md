# RL-010: protocolo, coleta e exportação de benchmark (2026-12-18)

Só desempenho (D-24: a telemetria de dirigibilidade é outro painel). Protocolo em [PERFORMANCE_BUDGET.md](../PERFORMANCE_BUDGET.md#protocolo-de-benchmark-rl-010).

## O que mudou
- `src/bench.rs`: além do resumo único de 5 s + 30 s (JSON e nomes de campos inalterados desde a RL-005), uma linha por segundo para a sessão inteira (`redlineBenchProgress`): FPS, quadro p50/p95/p99/máx, física por quadro p95/máx, memória linear do WASM (`memory_size`, só cresce: é reserva, não uso) e `cost_ms` (tempo do relatório anterior). Buffers de 1024 quadros reservados no início, sem alocação por quadro.
- `web/bench.html`: painel no canto superior direito, injetado por `web/build.sh` só nas variantes `bench` e `telemetry-bench`, com o commit carimbado (`-dirty` se houver mudança). "Exportar registro" e `window.redlineBenchRecord()` geram `redline-bench-record/1` com os campos do registro obrigatório, a janela de 30 s, uma linha por segundo, o custo do painel e `result.valid`.
- `web/build.sh`: injeta os painéis por variante e falha se o painel de benchmark aparecer em build sem `bench`.

## Registro Chrome (válido, com ressalvas)
| Campo | Valor |
|-------|-------|
| Ambiente | release, `python3 -m http.server` local, cache quente (sem `?cold`) |
| Navegador | Chrome 159 (Claude in Chrome, conduzido por agente) |
| SO | macOS (versão não registrada: o user agent é congelado) |
| Hardware | Apple M5, 10 núcleos lógicos, 16 GB; adaptador `ANGLE Metal Renderer: Apple M5` |
| Gráficos | WebGL2, canvas 2560×1440, viewport CSS 1275×871, DPR 2, qualidade padrão (sem níveis, D-21) |
| Build | `a04fb44494e7` (`webgl2-bench`) |
| Cenário | `playground-idle`: veículo parado na pista de testes, sem entrada |
| Método | `src/bench.rs` + `web/bench.html`, 5 s de aquecimento + 30 s, n = 1 |

| Resultado (janela de 30 s) | Valor |
|-----------|-------|
| Cobertura da janela | 99,95% (`valid: true`) |
| Quadros / FPS médio | 1618 / 53,96 |
| Quadro p50 / p95 / p99 / máx | 16,7 / 25,8 / 98,1 / 292,3 ms |
| Física por quadro p50 / p95 / p99 / máx | 0,3 / 0,9 / 4,4 / 153,1 ms |
| Memória linear WASM | 28.704.768 bytes (27,4 MiB), estável na sessão |
| READY | 869 ms |

Ressalvas: dois trechos de ~5 s com quedas (t = 8–12 s e 24–29 s, p95 por segundo até 151 ms) coincidem com consultas do agente à página e com a máquina ainda carregada (load average ~4 após builds). Fora deles, 60 FPS e p95 por segundo de 18,2–19,7 ms, coerente com a RL-003 (17,7–18,0 ms). **Não usar para comparação**; um registro conduzido por humano, sem automação, é o de referência.

Duas execuções anteriores foram **descartadas**: com builds em paralelo (FPS 51) e, nas duas, uma parada de ~28–30 s sem quadros com `hidden: false` (janela encoberta). A segunda tinha só 48% da janela coberta e o resumo parecia limpo (máx 75 ms), porque o quadro que encerra a parada cai fora da janela. Daí a checagem de cobertura (`valid`) no painel e na exportação.

## Registro Safari
**Não executado.** Depende do responsável humano (Safari 27.3): seguir o protocolo e anexar o JSON exportado.

## Custo do painel e da coleta
| Item | Medida |
|------|--------|
| `.wasm` bench (esta tarefa − bench anterior) | +1.389 bytes brutos / +669 Brotli 11 |
| `.wasm` bench − produção (total da instrumentação) | +20.448 brutos / +5.013 Brotli 11 |
| `index.html` bench (painel) | +5.979 brutos / +1.952 Brotli 11 (build `376ae4e66954`; o registro do Chrome usou o painel anterior, sem a regra única de validade) |
| Produção (`dist/webgl2`) | `.wasm`, `.js` e `index.html` idênticos byte a byte ao build anterior |
| Memória reservada a mais | 8 KiB (2 × 1024 `f32`) |
| Relatório por segundo (`cost_ms`: resumos, JSON, chamada JS e JS do painel) | mediana 0,2 ms, máx 4,9 ms (num trecho de queda), 1 vez por segundo |
| Painel JS por atualização | 43 atualizações, média 0,13 ms, máx 1,4 ms |
| Coleta por quadro (dois `push` e um `Instant::now()`, que no WASM é uma chamada a `performance.now()`) | abaixo da resolução do relógio (0,1 ms no Chrome); não medida |

Resolução: `performance.now()` e `Instant` no navegador têm 0,1 ms no Chrome; valores menores aparecem como 0. As medidas do painel cobrem só o JS: o recálculo de estilo, layout e pintura que a troca de texto provoca não entra. Com `?bench` o canvas tem 1280 px CSS; num viewport mais estreito que isso mais o painel (como os 1275 px deste registro) o painel cobre parte do canvas, o que pode mudar a composição em relação à RL-003 (não medido). Frame time não mostra o custo nesta cena (teto do vsync, como na D-22).

## Verificações
- `cargo fmt --check`; `cargo clippy --locked -- -D warnings` nativo e `wasm32`, sem features, `bench`, `telemetry` e `telemetry,bench`: sem avisos.
- `cargo test --locked`: 42 testes; com `--features bench,telemetry`: 48 (inclui `progress_reports_each_second_without_allocating` e `progress_drops_frames_past_its_capacity`).
- Builds `webgl2`, `webgl2-bench`, `webgl2-telemetry` e `webgl2-telemetry-bench`; checagens do `build.sh` (sem `telemetry` fora das variantes de telemetria, sem painel de benchmark fora das de `bench`, sem caminhos locais).

## Pendências
- Registro no Safari (humano).
- D-19 (hardware de referência) continua aberta: é escolha do dono do produto; o M5 é só a máquina medida.
- A sessão de 30 min e a revisão da métrica p95 ficam para a RL-012. Uma linha por segundo ocupa ~1800 linhas em 30 min no heap JS, fora da memória linear.
