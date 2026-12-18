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
- Parâmetros do veículo (D-23, aceita; implementado na RL-006 fase 1): `src/data/vehicle_prototype.ron`, incorporado com `include_str!` e parseado na inicialização (`ron` + `serde`). Grupos enxutos: chassi (massa, dimensões, deslocamento do centro de massa), rodas (raio, posições), motor (força por roda traseira, força de ré, `v_max`, subida e descida do acelerador), direção (ângulo máximo, `v_ref`, taxa, taxa de retorno), suspensão (repouso, curso, rigidez e amortecimento por eixo, força máxima), pneus (`friction_slip` por eixo, rigidez lateral), freios (força em N, resistência ao rolamento, coeficiente de arrasto) e ré (limiares de entrada e de permanência por sentido). Todos os valores são provisórios. RON inválido falha no boot e um teste parseia o arquivo incorporado.
- Dinâmica (RL-006, fase 1, implementada; todos os números são provisórios):
  - Velocidade longitudinal com sinal `v_long = linvel · eixo_frontal` (lateral `v_lat`, plana `v_h = |linvel.xz|`). Nunca `current_vehicle_speed`, que inclui a componente vertical.
  - Motor: `F = F_max · max(0, 1 − |v_long|/v_max)` por roda traseira, com rampa de subida e descida do acelerador em `FixedUpdate`.
  - Freio em newtons nos parâmetros; convertido para o impulso por passo do Rapier (`F · dt`) em um único ponto, para o parâmetro não mudar de sentido se o Hz mudar.
  - Resistência ao rolamento (constante) e arrasto (quadrático) como força externa ao chassi, com limite para nunca inverter o sinal da velocidade num passo. O `brake` do Rapier serve só ao pedal de freio, e o Rapier ignora `brake` quando `engine_force != 0`.
  - Direção: ângulo máximo reduzido com a velocidade (por exemplo `δ_max / (1 + (v/v_ref)²)`), com limite de taxa em rad/s e retorno ao centro mais rápido, aplicados por tick.
  - Rolagem e transferência de carga: o `roll_influence` do Rapier é fixo em 0,1 e privado (E17); medir (RL-006, E6 e E8) antes de decidir qualquer compensação própria.
- Testes headless: `MinimalPlugins + TransformPlugin`, `TimeUpdateStrategy::ManualDuration` e entrada roteirizada por tick físico.

## Input

Ações abstratas (`throttle`, `brake`, `steer`) alimentadas por teclado ou gamepad; touch poderá ser mais uma fonte. Ao perder foco, zerar entradas.

Teclado da RL-006 (implementado): W ou seta para cima acelera, S ou seta para baixo freia e dá ré, A/D ou setas laterais esterçam. Touch fica de fora.

Gamepad da RL-008 (implementado, D-13): RT acelera, LT freia e dá ré, analógico esquerdo esterça; ignorado quando a janela perde o foco. Mapeamento e limites no [relatório](benchmarks/2026-12-18-gamepad.md).

Máquina de marcha (aprovada, H3; implementada com T1 a T14), estado explícito `Forward` ou `Reverse`. Entradas: estado atual, `v_long` com sinal (positivo para frente), intenção do jogador (W, S, os dois ou nenhum) e limiares. Sem temporizadores: nada depende de tempo decorrido entre trocas.
- Limiares em m/s, configuráveis, provisórios e validados na leitura do RON (`hold ≥ engage`, todos ≥ 0): `reverse_engage_speed` (0,5) e `reverse_hold_speed` (0,6) para a ré; `forward_engage_speed` (0,5) e `forward_hold_speed` (0,6) para a marcha à frente. Os de entrada e de permanência por sentido podem diferir entre si (histerese assimétrica). Os 0,6 são só um ponto de partida sem medição; igualar `hold` a `engage` desliga a histerese.
- Intenção: W quer sentido positivo, S quer sentido negativo. Cada pedal usa o limiar do seu sentido, contra o `v_long` com sinal:

| Pedal único | Marcha atual | Condição de `v_long` | Resultado |
|---|---|---|---|
| S | `Forward` | `< reverse_engage_speed` | passa a `Reverse` e aplica motor de ré |
| S | `Forward` | `≥ reverse_engage_speed` | só freio (S se opõe ao movimento para frente); marcha inalterada |
| S | `Reverse` | `< reverse_hold_speed` | motor de ré |
| S | `Reverse` | `≥ reverse_hold_speed` | só freio; marcha inalterada |
| W | `Reverse` | `> −forward_engage_speed` | passa a `Forward` e aplica motor à frente |
| W | `Reverse` | `≤ −forward_engage_speed` | só freio (W se opõe ao movimento para trás); marcha inalterada |
| W | `Forward` | `> −forward_hold_speed` | motor à frente |
| W | `Forward` | `≤ −forward_hold_speed` | só freio; marcha inalterada |
| W e S | qualquer | qualquer | só freio, sem motor; marcha inalterada |
| nenhum | qualquer | qualquer | sem motor nem freio; só resistência (rolamento e arrasto); marcha inalterada |

- Leitura do sinal: um pedal cujo sentido coincide com o movimento (S com `v_long` negativo, W com `v_long` positivo) nunca freia, porque `v_long` fica abaixo (S) ou acima (W) do limiar; um pedal contrário ao movimento freia enquanto o movimento está no limiar ou além dele. A marcha só muda quando um pedal que dirige é de outro sentido que o da marcha atual, e isso só é permitido se o movimento não se opõe ao novo sentido no limiar de entrada ou além dele. A velocidade, sozinha, nunca troca a marcha.
- Histerese: com `hold > engage`, depois de entrar em `Reverse` a ré continua dirigindo na faixa entre os dois limiares, sem alternar entre freio e motor se a velocidade oscilar ali. Sem pedal contrário, nada troca a marcha.
- Cenário A, frenagem normal: o carro avança, S é mantido e solto antes de chegar ao limiar de entrada. O freio é limitado por impulso e não aplica motor; `v_long` diminui sem ficar abaixo de zero além da tolerância, e a marcha continua `Forward`. Nenhuma inversão espontânea.
- Cenário B, engate intencional da ré: o carro avança, S permanece pressionado, o freio reduz `v_long` e, ao ficar abaixo de `reverse_engage_speed`, a marcha passa a `Reverse`; o motor de ré passa a atuar pela rampa do acelerador e só então `v_long` cruza zero. Simétrico de `Reverse` para `Forward` com W.
- Invariantes testáveis: (I1) motor e freio nunca na mesma roda no mesmo tick; (I2) a marcha só muda por pedal que dirige, nunca só por velocidade nem com os dois pedais ou nenhum; (I3) nenhuma troca para uma marcha cujo sentido se opõe ao movimento no limiar de entrada ou além; (I4) em piso plano, com a causa sendo o freio ou o motor do jogador, `v_long` só cruza zero para negativo com `Reverse` engatada (e para positivo com `Forward`); o carro rolando para trás numa rampa não é coberto; (I5) a leitura do RON rejeita `hold < engage`; (I6) nenhuma dependência de temporizador.
- Testes unitários exigidos (especificação; cada cenário da revisão tem um teste, mais as sequências A e B):
  - T1: `Forward`, `v_long` positivo acima do limiar, S: só freio, marcha `Forward`.
  - T2: `Forward`, `v_long` abaixo de `reverse_engage_speed`, S mantido: passa a `Reverse` e aplica motor de ré.
  - T3: `Reverse`, `v_long` negativo, S: motor de ré, sem freio.
  - T4: `Reverse`, `v_long` negativo além do limiar, W: só freio, marcha `Reverse`.
  - T5: `Reverse`, `v_long` acima de `−forward_engage_speed`, W mantido: passa a `Forward` e aplica motor à frente.
  - T6: `Reverse` com `v_long` positivo (rolando para frente): S só freia; W passa a `Forward` e aplica motor à frente (compatível com o movimento) sem inverter o movimento.
  - T7: `Forward` com `v_long` negativo (rolando para trás): W só freia; S passa a `Reverse` e aplica motor de ré (compatível com o movimento).
  - T8: W e S juntos, em todas as combinações de marcha e velocidade: só freio, marcha inalterada.
  - T9: nenhum pedal, todas as combinações: sem motor nem freio, marcha inalterada.
  - T10: velocidade oscilando em torno dos limiares sem mudar o pedal: a marcha muda no máximo uma vez, nunca alterna, e com `hold > engage` não alterna entre freio e motor na faixa entre os dois.
  - T11: mudança de intenção com velocidade acima do limiar (de S para W em `Forward` a 5 m/s e o inverso em `Reverse` a −5 m/s): nenhuma troca para a marcha oposta ao movimento; o pedal oposto freia.
  - T12: limiares assimétricos (`reverse_*` diferente de `forward_*`): cada sentido usa só o seu par.
  - T13: sequência A (S solto acima do limiar): `v_long` não cresce, não fica abaixo de −0,05 m/s e a marcha segue `Forward`.
  - T14: sequência B e a simétrica: S mantido até a parada engata `Reverse` e o motor de ré atua pela rampa; `v_long` só cruza zero depois do engate; idem de `Reverse` para `Forward` com W.

Foco e teclado: pelo código do `bevy_winit`, a perda de foco emite `KeyboardFocusLost` e `prevent_default_event_handling` é verdadeiro por padrão (E18), mas **nada disso foi testado em navegador** nem a preservação de Cmd+R, Cmd+L e F5. A verificação é o RL006-05; só então `WEB_PLATFORM.md` é atualizado.

## Telemetria

Duas categorias com finalidades distintas, mais os logs técnicos (`info!`, `warn!`):

- **Benchmark (RL-010, feature `bench`):** FPS, frame time (p50/p95/p99), tempo de física, memória WASM, tempos de boot. Só desempenho. Interface: painel HTML (D-24) da variante `bench`, com exportação para registrar benchmarks.
- **Dirigibilidade (RL-006 fase 2, D-24 aceita, feature `telemetry`, implementada em `src/telemetry.rs`; painel em `web/telemetry.html`):** painel HTML fora do canvas, atualizado a 4 Hz (a cada 16 passos) por `redlineTelemetry(json)`, sem chamadas por quadro. Só valores derivados do estado real: `v_h`, `v_long`, `v_lat`, aceleração longitudinal, entradas efetivas e marcha, guinada, e por roda contato, `suspension_length`, `suspension_force` e saturação lateral. Fora do build padrão: a produção não contém o painel, seu código de ativação nem `redlineTelemetry` (D-22); `web/build.sh` injeta o painel só nas variantes `telemetry` e falha o build de produção se achar `telemetry` em qualquer arquivo.
- **Variantes de build:** `web/build.sh` gera um HTML por variante (`dist/webgl2`, `dist/webgl2-bench`, `dist/webgl2-telemetry`, `dist/webgl2-telemetry-bench`). A verificação é feita no HTML, no `.js` e no `.wasm` de produção.
- **Separação (aprovada, H5):** a regra final é `bench` só com métricas de desempenho e `telemetry` só com informações de dirigibilidade. O registro do estado do veículo (`log_vehicle`) saiu de `src/bench.rs` na fase 2 e foi substituído pela telemetria. Isso muda a instrumentação do `bench` e pode afetar comparações com benchmarks históricos (RL-003, RL-004, RL-005, cujos relatórios não são alterados).
- **Condição transitória (encerrada na fase 2):** na fase 1 o `log_vehicle` pode permanecer em `bench`. Ele não é métrica de desempenho e não deve ser lido como tal; a fase 1 não altera `src/bench.rs` nem antecipa a telemetria; a separação definitiva acontece na fase 2.

Existe hoje (RL-003, RL-005; antes da mudança acima): `src/bench.rs` mede `Time<Real>` e o tempo de física por passo e por quadro (campos `physics_*`; 5 s de aquecimento, 30 s de janela), envia um JSON único à página e registra no console o estado do veículo uma vez por segundo; `?bench` em `web/index.html` acrescenta tempos de carga, memória linear, erros e adaptador. Desde a RL-004 a medição só é compilada com a feature `bench` (`./web/build.sh webgl2 bench`; testes com `cargo test --locked --features bench`); o build de produção não a contém (D-22).

## Testes

Lógica pura em `cargo test` (nativo); boot e comportamento no navegador verificados por tarefa. Automação de navegador: decidir depois do primeiro boot. Falhas do loader: `web/test/faults.sh` gera cópias do build com uma falha cada, para conferência manual no navegador (RL-004).

## Câmera de acompanhamento (RL-006 fase 2)
`src/camera.rs`: o foco e o rumo (yaw do eixo frontal do chassi, que não muda com a marcha) são suavizados com `1 - exp(-taxa·dt)` (6 /s e 3,5 /s), um passo por tick fixo depois do `Writeback` do Rapier. Assim a trajetória só depende da sequência de ticks (idêntica a 30, 60 e 144 FPS) e a câmera anda em sincronia com o carro. Sem interpolação física (D-06). Distância 9 m atrás, 3,5 m acima, olhando 1 m acima do foco.

Nota (revisão da RL-006): "sem motor" na tabela da marcha é o **alvo** do pedal. O motor aplicado desce pela rampa `throttle_fall` (8 ticks de 1 a 0 com os valores provisórios) e nunca coexiste com freio na mesma roda (I1). I6 (sem temporizadores) é verificado por inspeção, sem teste próprio.
