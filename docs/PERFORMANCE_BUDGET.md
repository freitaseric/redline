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
