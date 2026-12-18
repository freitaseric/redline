# Technical Design Document (inicial)

Detalhes entram aqui depois que os spikes do primeiro marco confirmarem a stack. Camadas: [ARCHITECTURE](ARCHITECTURE.md).

## Stack candidata (versões publicadas no crates.io em 2026-12-17)

| Item               | Versão                                        | Situação                                             |
| ------------------ | --------------------------------------------- | ---------------------------------------------------- |
| bevy               | 0.20.1 (MSRV 1.97.1)                          | compilada e executada (RL-002)                       |
| bevy_rapier3d      | 0.37.0, `default-features = false`, só `dim3` | compilado e executado em WASM e nativo (RL-005, spike; D-02 em validação) |
| rapier3d           | 0.36.1 (`std`, `f32`; sem `parallel`)         | compilado (dependência do bevy_rapier3d)             |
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
- Parâmetros de veículo em arquivo de dados (a partir da RL-006).
- Testes headless: `MinimalPlugins + TransformPlugin`, `TimeUpdateStrategy::ManualDuration` e entrada roteirizada por tick físico.

## Input

Ações abstratas (`throttle`, `brake`, `steer`) alimentadas por teclado ou gamepad; touch poderá ser mais uma fonte. Ao perder foco, zerar entradas.

## Telemetria

FPS, frame time (p50/p95/p99), tempo de física, memória WASM, tempos de boot. Overlay no jogo e exportação para registrar benchmarks.

Existe hoje (RL-003, RL-005): `src/bench.rs` mede `Time<Real>` e o tempo de física por passo e por quadro (campos `physics_*`; 5 s de aquecimento, 30 s de janela), envia um JSON único à página e registra no console o estado do veículo uma vez por segundo; `?bench` em `web/index.html` acrescenta tempos de carga, memória linear, erros e adaptador. Desde a RL-004 a medição só é compilada com a feature `bench` (`./web/build.sh webgl2 bench`; testes com `cargo test --locked --features bench`); o build de produção não a contém (D-22).

## Testes

Lógica pura em `cargo test` (nativo); boot e comportamento no navegador verificados por tarefa. Automação de navegador: decidir depois do primeiro boot. Falhas do loader: `web/test/faults.sh` gera cópias do build com uma falha cada, para conferência manual no navegador (RL-004).
