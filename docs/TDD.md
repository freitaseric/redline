# Technical Design Document (inicial)

Detalhes entram aqui depois que os spikes do primeiro marco confirmarem a stack. Camadas: [ARCHITECTURE](ARCHITECTURE.md).

## Stack candidata (versões publicadas no crates.io em 2026-12-17)

| Item               | Versão                                        | Situação                                             |
| ------------------ | --------------------------------------------- | ---------------------------------------------------- |
| bevy               | 0.20.1 (MSRV 1.97.1)                          | compilada e executada (RL-002)                       |
| bevy_rapier3d      | 0.37.0, `default-features = false`, só `dim3` | compilado e executado em WASM e nativo (RL-005; D-02 aceita) |
| rapier3d           | 0.36.1 (`std`, `f32`; sem `parallel`)         | compilado (dependência do bevy_rapier3d)             |
| ron / serde        | 0.12.3 / 1.0.230 (`derive`)                   | no `Cargo.lock` e compiladas via `bevy_asset`; aprovadas como dependências diretas (D-23), **ainda não declaradas no `Cargo.toml`** (só na implementação da RL-006) |
| wasm-bindgen / cli | 0.2.130                                       | CLI deve ter a mesma versão do crate no `Cargo.lock` |

## Toolchain web (instalado em 2026-12-17, RL-001)

| Ferramenta                      | Versão  | Como                     |
| ------------------------------- | ------- | ------------------------ |
| rustc / cargo                   | 1.99.0  | já instalado             |
| target `wasm32-unknown-unknown` | 1.99.0  | `rustup target add`      |
| wasm-bindgen CLI                | 0.2.130 | `cargo install --locked` |
| wasm-opt (binaryen)             | 134     | `brew install binaryen`  |

Teste feito: `rustc` → `.wasm` → `wasm-opt` → execução no Node. A etapa do `wasm-bindgen` foi exercitada na RL-002 com o crate `wasm-bindgen =0.2.130`.

## Build web (RL-002)

`./web/build.sh [webgl2|webgpu] [bench]` gera `dist/<backend>/` ou, com `bench`, `dist/<backend>-bench/` (cargo → `wasm-bindgen --target web` → `wasm-opt -Os`), com `target/<variante>/` próprio (`DIST_DIR` e `CARGO_TARGET_DIR` mudam as raízes), e imprime o SHA-256 dos artefatos. Padrão: `webgl2`. Servir com `python3 -m http.server 8080 --bind 127.0.0.1 -d dist` e abrir `/webgl2/` ou `/webgpu/`. Nativo: `cargo run --locked --release`. O script remapeia os caminhos locais e falha se algum sobrar nos artefatos.

Features do Bevy (sem as padrão): `std`, `async_executor`, `bevy_asset`, `bevy_core_pipeline`, `bevy_log`, `bevy_pbr`, `bevy_render`, `bevy_window`, `bevy_winit`, `web`. O backend vem das features do crate (RL-003): `webgl2` (padrão, liga `bevy/webgl2`) ou `webgpu` (`--no-default-features --features webgpu`); um build liga só uma. **Produção: só `webgl2` (D-03 ACEITA).** `webgpu` é experimental e não entra no build de produção; mantê-lo compilável serve para reavaliar a cada upgrade do Bevy. Medições: [boot](benchmarks/2026-12-17-boot-cena-3d.md), [WebGL2 vs WebGPU](benchmarks/2026-12-17-webgl2-vs-webgpu.md).

## Simulação

- Física em passo fixo, separada da renderização, com limite de passos por frame.
- RL-005 (`src/physics.rs`): `RapierPhysicsPlugin::in_fixed_schedule()`, `Time<Fixed>` a 64 Hz e `TimestepMode::Fixed { dt: 1/64, substeps: 1 }`, ambos de `PHYSICS_HZ`. Não usar `TimestepMode::Fixed` fora de `FixedUpdate`: ele avança `dt` por execução, sem acumulador. Limite de passos por quadro: `Time<Virtual>::max_delta` (padrão 250 ms = 16 passos).
- Veículo: ponto de partida é o controlador raycast do Rapier (D-05); limites levantados no [spike](benchmarks/2026-12-17-physics-spike.md). Parâmetros do spike são provisórios e estão em constantes.
- Parâmetros do veículo (D-23, aceita; **especificado, não implementado**): `src/data/vehicle_prototype.ron`, incorporado com `include_str!` e parseado na inicialização (`ron` + `serde`). Grupos enxutos: chassi (massa, dimensões, deslocamento do centro de massa), rodas (raio, posições), motor (força por roda traseira, força de ré, `v_max`, subida e descida do acelerador), direção (ângulo máximo, `v_ref`, taxa, taxa de retorno), suspensão (repouso, curso, rigidez e amortecimento por eixo, força máxima), pneus (`friction_slip` por eixo, rigidez lateral), freios (força em N, resistência ao rolamento, coeficiente de arrasto) e ré (limiar de engate). Todos os valores são provisórios. RON inválido falha no boot e um teste parseia o arquivo incorporado.
- Dinâmica (RL-006, fase 1; **especificada, não implementada**; todos os números são provisórios):
  - Velocidade longitudinal com sinal `v_long = linvel · eixo_frontal` (lateral `v_lat`, plana `v_h = |linvel.xz|`). Nunca `current_vehicle_speed`, que inclui a componente vertical.
  - Motor: `F = F_max · max(0, 1 − |v_long|/v_max)` por roda traseira, com rampa de subida e descida do acelerador em `FixedUpdate`.
  - Freio em newtons nos parâmetros; convertido para o impulso por passo do Rapier (`F · dt`) em um único ponto, para o parâmetro não mudar de sentido se o Hz mudar.
  - Resistência ao rolamento (constante) e arrasto (quadrático) como força externa ao chassi, com limite para nunca inverter o sinal da velocidade num passo. O `brake` do Rapier serve só ao pedal de freio, e o Rapier ignora `brake` quando `engine_force != 0`.
  - Direção: ângulo máximo reduzido com a velocidade (por exemplo `δ_max / (1 + (v/v_ref)²)`), com limite de taxa em rad/s e retorno ao centro mais rápido, aplicados por tick.
  - Rolagem e transferência de carga: o `roll_influence` do Rapier é fixo em 0,1 e privado (E17); medir (RL-006, E6 e E8) antes de decidir qualquer compensação própria.
- Testes headless: `MinimalPlugins + TransformPlugin`, `TimeUpdateStrategy::ManualDuration` e entrada roteirizada por tick físico.

## Input

Ações abstratas (`throttle`, `brake`, `steer`) alimentadas por teclado ou gamepad; touch poderá ser mais uma fonte. Ao perder foco, zerar entradas.

Teclado da RL-006 (**especificado, não implementado**): W ou seta para cima acelera, S ou seta para baixo freia e dá ré, A/D ou setas laterais esterçam. Gamepad e touch ficam de fora.

Máquina de marcha (aprovada, H3; **especificada, não implementada**), estado explícito `Forward` ou `Reverse`. Entradas: estado atual, `v_long` com sinal, intenção do jogador (W e S) e limiares. Sem temporizadores: a proteção contra trocas indevidas vem só dessas entradas.
- Limiares configuráveis e provisórios: `reverse_engage_below` (entrada na ré, 0,5 m/s) e `forward_engage_below` (volta à frente, 0,5 m/s). Podem ter valores diferentes (histerese) se a RL-006 mostrar necessidade; a decisão fica registrada com a medição.
- Regras, em ordem de precedência:
  1. W e S juntos: só freio, sem motor, marcha inalterada.
  2. Pedal oposto ao movimento com `|v_long|` no mínimo no limiar: só freio. Em `Forward`, S com `v_long ≥ reverse_engage_below` freia; em `Reverse`, W com `v_long ≤ −forward_engage_below` freia. Vale também para o carro rolando no sentido contrário ao da marcha.
  3. Caso contrário o pedal aplica motor: em `Forward` com `v_long < reverse_engage_below`, S mantido muda para `Reverse` e aplica a força de ré; em `Reverse` com `v_long > −forward_engage_below`, W muda para `Forward`. O motor sobe pela rampa normal do acelerador, sem trava de tempo.
  4. Sem pedal: a marcha não muda; só resistência (rolamento e arrasto).
- A marcha só muda quando o pedal escolhe o sentido e a velocidade está abaixo do limiar; oscilar a velocidade perto do limiar sem mudar o pedal nunca troca a marcha. Depois de engatar, o motor empurra para longe do limiar.
- Invariantes testáveis: motor e freio nunca na mesma roda; nenhuma troca com `|v_long|` acima do limiar; troca só por intenção do jogador.
- Testes unitários exigidos, no mínimo: (1) `Forward` com S em velocidade positiva; (2) `Forward` perto de zero com S mantido; (3) `Reverse` acelerando com S; (4) `Reverse` com W; (5) os dois pedais; (6) velocidade oscilando perto do limiar, com e sem mudar o pedal, sem alternar a marcha; (7) mudança de sentido com velocidade acima do limiar.

Foco e teclado: pelo código do `bevy_winit`, a perda de foco emite `KeyboardFocusLost` e `prevent_default_event_handling` é verdadeiro por padrão (E18), mas **nada disso foi testado em navegador** nem a preservação de Cmd+R, Cmd+L e F5. A verificação é o RL006-05; só então `WEB_PLATFORM.md` é atualizado.

## Telemetria

Duas categorias com finalidades distintas, mais os logs técnicos (`info!`, `warn!`):

- **Benchmark (RL-010, feature `bench`):** FPS, frame time (p50/p95/p99), tempo de física, memória WASM, tempos de boot. Só desempenho. Interface: painel HTML (D-24) da variante `bench`, com exportação para registrar benchmarks.
- **Dirigibilidade (RL-006 fase 2, D-24 aceita, feature `telemetry`; **especificada, não implementada**):** painel HTML fora do canvas, atualizado a 4 Hz (a cada 16 passos) por `redlineTelemetry(json)`, sem chamadas por quadro. Só valores derivados do estado real: `v_h`, `v_long`, `v_lat`, aceleração longitudinal, entradas efetivas e marcha, guinada, e por roda contato, `suspension_length`, `suspension_force` e saturação lateral. Fora do build padrão: a produção não contém o painel, seu código de ativação nem `redlineTelemetry` (D-22).
- **Variantes de build:** `web/build.sh` passa a gerar um HTML por variante (`dist/webgl2`, `dist/webgl2-bench`, `dist/webgl2-telemetry`, `dist/webgl2-telemetry-bench`). A verificação é feita no HTML, no `.js` e no `.wasm` de produção.
- **Separação (aprovada, H5):** o registro do estado do veículo hoje em `src/bench.rs` (`log_vehicle`) é movido para a telemetria na fase 2. Isso muda a instrumentação do `bench` e pode afetar comparações com benchmarks históricos (RL-003, RL-004, RL-005, cujos relatórios não são alterados).

Existe hoje (RL-003, RL-005; antes da mudança acima): `src/bench.rs` mede `Time<Real>` e o tempo de física por passo e por quadro (campos `physics_*`; 5 s de aquecimento, 30 s de janela), envia um JSON único à página e registra no console o estado do veículo uma vez por segundo; `?bench` em `web/index.html` acrescenta tempos de carga, memória linear, erros e adaptador. Desde a RL-004 a medição só é compilada com a feature `bench` (`./web/build.sh webgl2 bench`; testes com `cargo test --locked --features bench`); o build de produção não a contém (D-22).

## Testes

Lógica pura em `cargo test` (nativo); boot e comportamento no navegador verificados por tarefa. Automação de navegador: decidir depois do primeiro boot. Falhas do loader: `web/test/faults.sh` gera cópias do build com uma falha cada, para conferência manual no navegador (RL-004).
