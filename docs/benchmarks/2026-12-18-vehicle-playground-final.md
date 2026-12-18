# RL-006 relatório final (fases 1 e 2)

Data: 2026-12-18. Fase 1 e D-05: [relatório da fase 1](2026-12-18-vehicle-playground-fase1.md) (D-05 aceita no gate). Este relatório cobre a fase 2. Números de simulação vêm de testes headless determinísticos (`cargo test --locked -- --nocapture`); o que depende de navegador e de relógio real está marcado.

## Implementado na fase 2
- **Câmera de acompanhamento** (`src/camera.rs`): foco e rumo suavizados por `1 - exp(-taxa·dt)`, um passo por tick fixo depois do `Writeback` do Rapier. Segue o rumo do chassi (não muda com a marcha). Sem interpolação física (D-06 intacta).
- **Telemetria** (`src/telemetry.rs`, feature `telemetry`): snapshot a cada 16 ticks (4 Hz) com `v_h`, `v_long`, `v_lat`, `a_long`, guinada, marcha, motor/freio/esterço efetivos e, por roda, contato, comprimento e força da suspensão e saturação lateral. Nunca usa `current_vehicle_speed`. Painel HTML fora do canvas em `web/telemetry.html`.
- **Variantes** (`web/build.sh webgl2 [bench] [telemetry]`): `webgl2`, `webgl2-bench`, `webgl2-telemetry`, `webgl2-telemetry-bench`. O painel é injetado só nas variantes `telemetry`; o build de produção falha se encontrar `telemetry` em qualquer arquivo.
- **bench x telemetry**: `log_vehicle` saiu de `src/bench.rs`; o bench só mede desempenho. Pode afetar comparações com RL-003, RL-004 e RL-005 (relatórios não alterados).

## RL006-06 câmera e jitter (headless, 64 Hz, carro a 10 m/s em coast)
- Trajetória da câmera a 30, 60 e 144 FPS: diferença máxima 0 m em 896 ticks (limite 2 cm). É **estrutural**: a câmera avança por tick fixo, então o teste prova a independência de FPS, não a suavização contra quadros irregulares.
- Sem inversão: em marcha à ré e em curva o produto entre o rumo da câmera e o do chassi ficou ≥ 0,915 (limite provisório do teste: 0,8).
- Jitter do carro **no mundo** (irregularidade do deslocamento por quadro, passo médio entre parênteses): 30 FPS rms 5,1 cm, máx. 14,4 cm (31,2 cm); 60 FPS rms 3,6 cm, máx. 14,8 cm (15,6 cm); 144 FPS rms 7,3 cm, máx. 8,7 cm (6,5 cm). A 144 FPS há quadros sem passo de física e quadros com 15,6 cm.
- Jitter do carro **no enquadramento** (variação por quadro da posição do carro no referencial da câmera): ≤ 0,1 cm nas três taxas. A câmera anda em bloco com o carro; o que oscila é o mundo em relação à tela.
- Limites provisórios dos testes: jitter no mundo ≤ 20 cm por quadro e no enquadramento ≤ 2 cm, a 10 m/s.
- Leitura: o jitter vem de 64 Hz contra a taxa de quadros e é maior em telas de alta taxa. Isso **não** foi corrigido (D-06 proíbe interpolação sem aprovação). Se o jogador perceber o tremor, a interpolação é atividade separada, com medições e proposta para aprovação humana. Ainda não houve avaliação visual em navegador.

## RL006-08 telemetria
- Snapshot igual ao estado direto do mesmo tick (teste headless, tolerância 1e-4 relativa): ok. Taxa por tempo simulado: 4,0 Hz em 30 s (tolerância ±10%): ok.
- Produção sem painel nem ativação: `redlineTelemetry` com 0 ocorrências em `index.html`, `redline.js` e `redline_bg.wasm` das variantes `webgl2` e `webgl2-bench`; nas variantes telemetry, 2/2/1. Painel (`id="telemetry"`) só nas telemetry.
- **Frequência real de 4 Hz no navegador:** Safari 27.3 (informado pelo responsável, aba visível, `redlineTelemetryStats`): 4,025 Hz, dentro de ±10%. Janela exata de medição e tempo de condução não informados. Chrome (informado pelo responsável, aba visível): 4 Hz ok, valor numérico e versão não informados. No painel do app (Chrome ANGLE/Metal), escondido, o jogo rodou a 1,3 a 2,7 quadros por segundo, com o `max_delta` de 250 ms a simulação anda a ¼ do tempo real e deu 1 snapshot por segundo; é artefato do painel escondido ou em segundo plano, não do jogo. Para medir: abrir `dist/webgl2-telemetry/index.html` em aba visível, dirigir 30 s e, no console, `(s => s.calls / ((s.last - s.first) / 1000))(redlineTelemetryStats)`. O painel foi confirmado visualmente (valores, marcha R em ré, quatro rodas).

## Tamanho do .wasm (otimizado com wasm-opt, bytes)
| Variante | Tamanho | vs produção |
|---|---|---|
| RL-005 produção | 22.020.279 | |
| fase 1 produção | 22.061.805 | |
| produção (agora) | 22.063.647 | 0 |
| bench | 22.082.710 | +19.063 |
| telemetry | 22.077.765 | +14.118 |
| telemetry + bench | 22.098.056 | +34.409 |
Brotli não medido (sem `brotli` na máquina). Dependências: só `ron` e `serde` (já aprovadas), sem outras.

## Verificação executada
- `cargo fmt --check`; `cargo clippy --locked -D warnings` (nativo, wasm32 e `--all-targets`) com e sem `bench` e `telemetry`: limpos.
- `cargo test --locked`: 40 testes; 42 com `bench` ou `telemetry`; 44 com os dois.
- Build WASM WebGL2 das quatro variantes: ok. Produção no Chrome (painel do app): READY em 493 ms, sem erro de console, sem painel.

## Verificação manual pelo responsável (2026-12-18, sem números informados)
O responsável humano executou os testes manuais listados e informou que todos passaram: RL006-05 (troca de aba com W apertado, `scrollY`, Cmd+R/Cmd+L/F5 com o canvas em foco), RL006-09 (condução e frame time nos navegadores) e os 4 Hz (Safari 27.3 em 4,025 Hz; Chrome ok). Não foram informados as versões exatas do Chrome, os valores de frame time p50/p95 nem o tempo de condução; esses números **não estão registrados** e não foram reproduzidos por mim.

## Não verificado por mim
- Frame time p50/p95 e 5 min de condução: aprovados pelo responsável, sem valores.
- Jitter visual em tela real (só medido headless), determinismo nativo contra WASM e `webgl2-bench` e `webgl2-telemetry-bench` abertos em navegador.
