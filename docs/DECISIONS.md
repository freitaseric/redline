# Decisões e hipóteses

Status: `ABERTA` → `VALIDANDO` → `ACEITA` / `REJEITADA`. Aceitar exige evidência e revisão por quem não a produziu.

## Decididas pelo produto
Web-first; PWA; desktop primeiro; mobile no futuro; nativo secundário.

## Evidência já coletada (2026-12-17, leitura de fontes; nada compilado)
- E1: `bevy_rapier3d 0.37.0` declara `bevy ^0.20` e `rapier3d ^0.36.1` (crates.io).
- E2: em Bevy 0.20.1 a feature `webgpu` sobrepõe `webgl2`; um build usa um só backend. `default_platform` ativa `webgl2`. [Cargo.toml](https://github.com/bevyengine/bevy/blob/v0.20.1/Cargo.toml), [examples README](https://github.com/bevyengine/bevy/blob/v0.20.1/examples/README.md)
- E3: o mesmo README chama WebGPU de experimental e diz que a execução no navegador é single-thread, com possível engasgo de áudio.
- E4: `bevy_rapier3d 0.37.0` tem `RayCastVehicleController`; `rapier3d 0.36.1` tem `DynamicRayCastVehicleController` (docs.rs).
- E5: `avian3d 0.8.0` declara `bevy ^0.20` (crates.io).

## Evidência medida na RL-003 (2026-12-17, Chrome 159 e Safari 27.3, Apple M5)
- E6: E2 confirmado no código instalado (`bevy_render-0.20.1/src/settings.rs:72-82`): backend escolhido na compilação; features de crate `webgl2` (padrão) e `webgpu`.
- E7: os dois builds rodam a cena no Chrome sem erros; frame time igual, no teto do vsync (p50 16,6–16,7 ms, p95 17,7–18,0 ms).
- E8: WebGPU: `.wasm` Brotli 2.680.362 vs 3.220.676 bytes (−16,8%); memória linear 43,5 vs 26,6 MB; sombra com borda dura vs suave; sem nome de adaptador.
- E9: no WebGL2 o Bevy desativa OIT, BackgroundMotionVectors, SSAO e Atmosphere; no WebGPU todos carregam. [Relatório](benchmarks/2026-12-17-webgl2-vs-webgpu.md)
- E10: Safari 27.3 padrão: WebGL2 roda (p50 17 ms, p95 18 ms, sem erros); WebGPU obtém adaptador mas o Bevy encerra com `Fragment module is invalid` (validação do shader), tela preta. `navigator.gpu` presente não garante que o build WebGPU funcione.

## Evidência medida na RL-005 (2026-12-17, Chrome 159 e nativo, Apple M5; Safari 27.3 informado pelo responsável humano em 2026-12-18, sem métricas)
- E11: `bevy_rapier3d 0.37.0` com `default-features = false` e só `dim3` compila e roda em WASM WebGL2 (Chrome 159) e no nativo; `rapier3d` com `std`/`f32`, sem `parallel`; nenhuma feature nova do Bevy. `.wasm` de produção +3,59 MB bruto, **+0,72 MB em Brotli** (3,22 → 3,93 MB).
- E12: `TimestepMode::Fixed` avança `dt` por execução, sem acumulador; com `in_fixed_schedule()` e `Time<Fixed>` a 64 Hz, a mesma entrada por tick dá posição final idêntica com quadros de 30, 60 e 144 FPS e repetição idêntica bit a bit no nativo (testes headless).
- E13: `Time<Virtual>::max_delta` padrão = 250 ms → no máximo 16 passos por quadro; trava de 5 s e quadros de +60 ms no Chrome sem explosão nem perda de contato.
- E14: física (sync + passo + writeback) p95 de 0,2 ms por quadro no Chrome (cena trivial; resolução do relógio 0,1 ms).
- E15: limites do `RayCastVehicleController`: pneu sem curva de escorregamento, sem resistência ao rolamento, freio como impulso por passo, chassi só acorda com força de motor positiva, velocidade reportada inclui componente vertical. [Relatório](benchmarks/2026-12-17-physics-spike.md)

## Evidência da auditoria da RL-006 (2026-12-18; leitura de fontes e testes existentes, nada medido em navegador)
- E16: `ron 0.12.3` e `serde 1.0.230` (com `derive`) estão no `Cargo.lock` e são compilados para `wasm32` como dependências do `bevy_asset` (`cargo tree --locked --target wasm32-unknown-unknown -i ron`). O `bevy_asset 0.20.1` usa `ron` internamente (arquivos `.meta`); não foi localizado um carregador de RON genérico para dados de jogo. Impacto no `.wasm` de dependê-las diretamente: não medido.
- E17: no `rapier3d 0.36.1` (`ray_cast_vehicle_controller.rs`): `roll_influence` fixo em 0,1 e privado (linhas 155 e 200), o que atenua a rolagem e a transferência lateral de carga; `brake` é ignorado quando `engine_force != 0` (linha 613); círculo de atrito por roda limitado por `suspension_force · dt · friction_slip`, com fator 0,5 na parcela longitudinal (linhas 640-660); `friction_slip` e a rigidez lateral são por roda. `VehicleWheelState` expõe `suspension_length`, `suspension_force`, `forward_impulse`, `side_impulse` e `is_in_contact`.
- E18: pelo código do `bevy_winit 0.20.1` e do `bevy_input 0.20.1`, a perda de foco emite `KeyboardFocusLost` (solta as teclas) e `prevent_default_event_handling` é `true` por padrão. Não testado em navegador; Cmd+R, Cmd+L e F5 podem ser bloqueados e precisam de verificação (RL-006, RL006-05).
- E19: RL-006 fase 1 (headless, `docs/benchmarks/2026-12-18-vehicle-playground-fase1.md`): aderência até 1,41 g a 15 m/s com `friction_slip` 1,5; rolagem 0,9° a 12 m/s (15° com rigidez 12); sobre-esterço só com grip dianteiro > traseiro; `SoftCcd` necessário contra penetração de 8 cm a 10 m/s. Chrome: build carregou e respondeu a teclas sintéticas. D-05 segue VALIDANDO até o gate humano.
- E20: RL-006 fase 2 (headless, `docs/benchmarks/2026-12-18-vehicle-playground-final.md`): câmera por tick fixo dá trajetória idêntica a 30, 60 e 144 FPS; jitter do carro no mundo chega a 14,8 cm por quadro (≈1 tick a 10 m/s) e é de 0,1 cm no enquadramento; produção sem `redlineTelemetry`; `.wasm` +14 KB (telemetry) e +19 KB (bench) sobre a produção. Interpolação não foi avaliada (D-06); frequência real de 4 Hz e frame time no navegador pendentes.

## Abertas
| ID | Hipótese / pergunta | Evidência necessária | Risco | Critério de decisão | Tarefa |
|----|---------------------|----------------------|-------|---------------------|--------|
| D-01 | Bevy é adequado para web | cena 3D em Chrome e Safari; tamanho e boot | bundle grande, lacunas web | dentro do orçamento ou plano de redução | RL-002 |
| D-04 | Thread única basta | frame time e áudio medidos | física + render estourarem o frame | threads só com ganho medido; exigem COOP/COEP | RL-012 |
| D-07 | Build: script `cargo` + `wasm-bindgen` + `wasm-opt`, ou Trunk | protótipo | complexidade | o mais simples que atenda dois backends e SW | RL-002 |
| D-08 | Camada web em TS/JS sem framework nem bundler | loader funcional | UI externa crescer | bundler só com necessidade real | RL-004 |
| D-10 | Alcance do offline | teste de quota e despejo | prometer o que não funciona | só anunciar o testado | após M1 |
| D-11 | Carregamento inicial mínimo + assets sob demanda | medição de boot | telas de espera longas | orçamento de boot | RL-004 (sem etapa de assets ainda: a cena é gerada em código; reavaliar quando houver assets) |
| D-12 | Compressão de textura/geometria | suporte no Bevy e custo de decoder | memória e download | ganho líquido medido | M2 |
| D-14 | Hospedagem estática com HTTPS, MIME, Brotli e headers | escolha de provedor (gasto e publicação: aprovação humana) | headers indisponíveis | atende D-04 e D-09 | após M1 |
| D-15 | Armazenamento de save/config | comparar localStorage e IndexedDB | despejo de dados | sem perda em atualização | M2 |
| D-16 | Matriz de navegadores | testes reais | suporte prometido sem teste | só listar o testado | RL-012 |
| D-17 | Mesmo código para nativo e WASM | build dos dois | `cfg` espalhado | diferenças isoladas em um módulo | RL-002 |
| D-18 | Determinismo (`enhanced-determinism`) é necessário | requisitos de replay/ghost | custo de desempenho | só ativar com requisito | M2 |
| D-19 | Hardware de referência | escolha do dono do produto | orçamento sem sentido | GPU integrada intermediária como piso proposto | RL-010 (protocolo entregue, com o hardware de cada medição registrado; a escolha do hardware de referência segue pendente com o dono do produto) |
| D-20 | Git LFS para assets binários | tamanho dos primeiros assets | repositório inchado | decidir antes do primeiro binário grande | M2 |
| D-21 | Níveis de qualidade gráfica escalável e limites de shaders por backend (WebGL2 não tem compute) | mesma cena nos dois backends, com e sem sombras/pós-processamento | visual divergente; efeitos só-WebGPU | cada nível dentro do frame budget e com fallback WebGL2 | RL-003 (parcial: E9; níveis de qualidade não testados, exigem cena representativa; proposta: tarefa própria) |

## Em validação (RL-002 aceita; evidência ainda parcial)
| ID | Situação | Evidência |
|----|----------|-----------|
| D-01 | VALIDANDO | cena 3D no Chrome 159 (WebGL2) e no Safari 27.3 (informado pelo responsável humano; backend não registrado). Medições do build anterior ao remapeamento de caminhos: `.wasm` 3,2 MB (Brotli 11); boot 7,6 s na primeira carga em servidor local (meta a 50 Mbps não medida). [Registro](benchmarks/2026-12-17-boot-cena-3d.md) |
| D-07 | VALIDANDO | `web/build.sh [webgl2\|webgpu] [bench]` (`cargo` + `wasm-bindgen` + `wasm-opt`), sem Trunk; dois backends em `dist/<backend>/` (RL-003), variante de benchmark em `dist/<backend>-bench/` (RL-004). SW gerado pelo mesmo script (RL-011) |
| D-17 | VALIDANDO | mesmo código compila e roda nativo (Metal) e WASM; dois `cfg(target_arch = "wasm32")` em `src/main.rs` (módulo `web` e bloco com os sinais de pronto e de falha), código web em `src/web.rs` |
| D-13 | VALIDANDO | RL-008: gamepad via `bevy_gilrs` (dependência aprovada pelo responsável humano em 2026-12-18). Com um controle Xbox físico, eixos, gatilhos analógicos e reconexão corretos no Chrome 159 e no Safari 27.3; numa primeira rodada o Safari não expôs o controle, causa não determinada. Outros controles não testados. [Relatório](benchmarks/2026-12-18-gamepad.md) |
| D-09 | VALIDANDO | RL-011: Service Worker próprio (`web/sw.js`), um cache por versão com hash por arquivo e ativação só com aceite. Alternativa descartada: nomes com hash, que também protegeriam a primeira visita, mas mudam o loader, o benchmark e os testes de falha. No Chrome 159 a atualização foi atômica e uma publicação misturada foi recusada; sem worker (primeira visita ou recarga forçada) não há essa proteção. Safari não verificado. [Relatório](benchmarks/2026-12-18-pwa.md) |
| D-08 | VALIDANDO | RL-004: loader em JS puro no `web/index.html`, sem framework nem bundler; estados e falhas testados no Chrome 159; Safari 27.3 só inicialização normal (READY em 1010 ms). [Relatório](benchmarks/2026-12-17-loader-resiliencia.md) |

## Aceitas
| ID | Decisão | Evidência | Aprovação |
|----|---------|-----------|-----------|
| D-03 | **ACEITA.** WebGL2 é o backend gráfico único de produção. WebGPU fica como tecnologia experimental, fora do build de produção (compilável com `./web/build.sh webgpu`). Adotar WebGPU no futuro exige compatibilidade comprovada no Chrome e no Safari e justificativa técnica baseada em benchmarks representativos. | E6–E10 (RL-003): sem ganho de desempenho medido (os dois no teto do vsync); WebGPU −16,8% de `.wasm` em Brotli, +17 MB de memória linear, sombra divergente, e falha no Safari 27.3 (`Fragment module is invalid`) mesmo com adaptador presente. Limitações preservadas no relatório: cena trivial, um único hardware (Apple M5), cache frio em servidor local, cache de shaders não controlado, FPS limitado pelo vsync, só memória linear medida, n=1 com cache frio por combinação, **Safari WebGL2 com só 1 execução com cache quente** (o protocolo previa 3) e Safari WebGPU sem execução válida. [Relatório](benchmarks/2026-12-17-webgl2-vs-webgpu.md) | Product Owner, 2026-12-17 |
| D-02 | **ACEITA.** Rapier (`bevy_rapier3d =0.37.0`, `default-features = false`, só `dim3`) é a física do M1. Upgrades do Bevy ficam presos ao `bevy_rapier3d`. | E11, E13, E14 (RL-005): compila e roda em WASM WebGL2 (Chrome 159; Safari 27.3 informado pelo responsável humano, sem métricas) e no nativo; +0,72 MB em Brotli; física p95 0,2 ms por quadro em cena trivial. [Relatório](benchmarks/2026-12-17-physics-spike.md) | Product Owner, 2026-12-18 |
| D-06 | **ACEITA.** Física em `FixedUpdate` a 64 Hz (`Time<Fixed>`), `TimestepMode::Fixed` com o mesmo `dt` e `in_fixed_schedule()`; limite de passos por quadro via `Time<Virtual>::max_delta` (250 ms = 16 passos); renderização independente, sem interpolação por enquanto. | E12, E13 (RL-005): mesma posição final a 30/60/144 FPS; repetição idêntica no nativo; trava de 5 s e quadros lentos sem explosão no Chrome. Não executados e aceitos como pendência: aba oculta real (Chrome e Safari) e CPU 4x (Chrome). | Product Owner, 2026-12-18 |
| D-22 | **ACEITA.** A instrumentação de benchmark (`src/bench.rs`) só é compilada com a feature `bench` (`./web/build.sh webgl2 bench`); o build de produção não a contém e `?bench` não a reintroduz. | RL-004: custo medido de 8.336 bytes brutos / 3.784 Brotli no `.wasm`, 32 KiB alocados e um sistema por quadro em todo jogador; artefato de produção sem `redlineBench`; build de benchmark funcional no Chrome 159 com `?bench`. Impacto em frame time não mensurável na cena atual (teto do vsync). [Relatório](benchmarks/2026-12-17-loader-resiliencia.md) | Responsável humano (aceite da RL-004), 2026-12-17 |
| D-23 | **ACEITA.** Os parâmetros do veículo ficam em um arquivo RON (`src/data/vehicle_prototype.ron`), incorporado ao binário com `include_str!` e parseado na inicialização, com `ron =0.12.3` e `serde =1.0.230` (`derive`) como dependências diretas. Todos os valores iniciais são **provisórios** e identificados como tais no arquivo. Parâmetros iniciais em grupos enxutos: chassi, rodas, motor, direção, suspensão, pneus, freios e ré. RON inválido falha no boot (o loader exibe o erro) e um teste parseia o arquivo incorporado. **Revisão futura:** reavaliar o carregamento externo como asset (sem rebuild) se o ciclo de recompilação atrapalhar a calibração, ou quando houver vários veículos, e reavaliar se o RON pode ser trocado por outro formato; qualquer mudança passa por nova decisão. | Alternativa B (asset externo) descartada por ora: exige carregador próprio (E16), carga assíncrona, falhas de rede e coerência com o Service Worker (D-09); o ganho (mudar sem recompilar) não foi medido. A edição do `Cargo.toml` só ocorre durante a implementação da RL-006; impacto no `.wasm` ainda a medir. | Responsável humano, 2026-12-18 |
| D-24 | **ACEITA.** A telemetria de dirigibilidade é um painel HTML fora do canvas, alimentado pelo runtime a 4 Hz por uma importação `wasm-bindgen` (`redlineTelemetry`), compilado só com a feature `telemetry`. A produção não contém o painel, seu código de ativação nem `redlineTelemetry` (HTML, `.js` e `.wasm`); `web/build.sh` gera um HTML por variante (produção, `bench`, `telemetry`, `telemetry` + `bench`). Telemetria de dirigibilidade (`telemetry`), benchmark (`bench`, só desempenho) e logs técnicos (`info!` e `warn!`) são categorias separadas. A velocidade exibida deriva do estado da simulação, nunca de `current_vehicle_speed`; só entram valores confiáveis e com significado claro. | Overlay Bevy (A) descartado: exigiria `bevy_ui` e `bevy_text`, hoje fora das features do `Cargo.toml`; impacto no `.wasm` não medido. Segue o princípio da D-22. A frequência real de 4 Hz e a ausência em produção só serão verificadas na RL-006 (RL006-08). | Responsável humano, 2026-12-18 |
| D-05 | **ACEITA.** O controlador raycast do Rapier (`RayCastVehicleController`) é a base de veículo do REDLINE, com dirigibilidade simcade ajustada por parâmetros (aderência por eixo, suspensão, esterço, freio, ré). Limites aceitos e conhecidos: sem curva de deriva nem wheelspin realista (círculo de atrito por roda), rolagem atenuada pelo `roll_influence` fixo, sobre-esterço só com grip dianteiro maior que o traseiro, chassi sem sleeping. **Revisão futura:** se a fase 2 ou o jogo exigirem sobre-esterço, derrapagem ou rolagem que parâmetros não alcançam, propor controlador próprio ou híbrido por nova decisão. | Evidência E1 a E8 em `docs/benchmarks/2026-12-18-vehicle-playground-fase1.md` (headless, passo fixo de 64 Hz) e E19; Chrome e Safari 27.3 carregaram o build sem erro. Teclado e foco no Safari ainda não verificados (RL006-05). | Responsável humano, 2026-12-18 |

Nota de transição da D-24 (não altera a decisão): `bench` fica só com métricas de desempenho e `telemetry` só com dirigibilidade, mas o registro de estado do veículo de `src/bench.rs` só é movido na fase 2 da RL-006. Durante a fase 1 ele pode permanecer em `bench`, sem ser métrica de desempenho e sem antecipar a telemetria. Os relatórios das RL-003, RL-004 e RL-005 não são reescritos.

## Riscos Web-first/PWA
| Risco | Mitigação |
|-------|-----------|
| `.wasm` grande | features mínimas do Bevy, perfil de release por tamanho, `wasm-opt`, medir desde RL-002 |
| WebGPU ausente ou instável | build WebGL2 |
| Iteração lenta (compilação) | medir; nativo para lógica |
| Service Worker servindo versão velha | cache por versão com hash por arquivo e botão de atualização (D-09) |
| Memória estourar em carregamento | carregar em etapas, medir pico |
| Aba suspensa quebrar física | pausa e limite de delta |
| Áudio bloqueado ou engasgando | gesto inicial; medir |
| Upgrades do Bevy quebrarem API | fixar versões; upgrade é tarefa própria |
