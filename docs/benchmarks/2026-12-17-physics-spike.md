# Physics Spike: Rapier no navegador com veículo raycast mínimo (RL-005)

Validação de `bevy_rapier3d 0.37.0` com Bevy 0.20.1, WASM e WebGL2, com passo fixo e um veículo de quatro rodas raycast. Separação usada: **Medido** (executado e registrado aqui), **Não verificado** (declarado como tal). Os parâmetros do veículo são **provisórios** do spike, não especificação de carro (GDD: "a definir").

## Ambiente
| Item | Valor |
|------|-------|
| Código | `28a7bb1` (branch `task/RL-005-physics-spike`, base `c8022e0`). O build de produção foi gerado antes da última edição do `src/bench.rs`, que não entra nele; o de benchmark, do código de `28a7bb1` |
| Hardware / SO | Apple M5, 16 GB / macOS 27.3 |
| Navegadores | Chrome 159.0.8154.108 (Claude in Chrome, DPR 2, viewport CSS 1275×831). Safari 27.3: funcionou segundo o responsável humano (2026-12-18); sem métricas, backend ou log registrados |
| Servidor | `python3 -m http.server` em localhost:8081 servindo `dist/`, sem compressão |
| Build | `DIST_DIR=dist/rl005 CARGO_TARGET_DIR=target/rl005 ./web/build.sh webgl2 [bench]`; base: o mesmo com `rl005-base` no commit `c8022e0` |
| Versões | Bevy 0.20.1, bevy_rapier3d 0.37.0, rapier3d 0.36.1, parry3d 0.31.1, nalgebra 0.35.0, wasm-bindgen 0.2.130, rustc 1.99.0, wasm-opt 134, Node 26.11.1 (Brotli 11) |

## Arquitetura do spike (`src/physics.rs`)
- `RapierPhysicsPlugin::<NoUserData>::default().in_fixed_schedule()`: sincronização, passo e writeback do Rapier rodam em `FixedUpdate`.
- `Time::<Fixed>::from_hz(64.0)` e `TimestepMode::Fixed { dt: 1/64, substeps: 1 }`, os dois derivados da constante `PHYSICS_HZ`. O `TimestepMode` é inserido antes do plugin, que só o inicializa e avisaria se não fosse `Fixed` em `FixedUpdate`.
- **Armadilha confirmada no código:** `TimestepMode::Fixed` avança `dt` a cada execução do sistema, sem acumulador (`bevy_rapier3d-0.37.0/src/plugin/configuration.rs:24-32`). No `PostUpdate` padrão a física acompanharia o FPS; em `FixedUpdate` o acumulador é o do Bevy.
- Chassi: `RigidBody::Dynamic`, caixa 4,0 × 0,7 × 1,8 m, 1200 kg, `Ccd::enabled()`, `Sleeping::disabled()` e `RayCastVehicleController` com 4 `VehicleWheel` (sem corpos de roda). Piso e quatro paredes `RigidBody::Fixed` (arena 60 × 60 m).
- Entrada: `VehicleInput { throttle, brake, steer }`; `read_keyboard` (W/S/A/D ou setas) em `Update`, `apply_input` em `FixedUpdate` antes de `PhysicsSet::SyncBackend`. S freia em movimento e dá ré abaixo de 0,5 m/s. Tração traseira, direção nas rodas dianteiras.
- Visual: cubo vermelho, cilindros nas rodas (`VehicleWheel::local_transform`), câmera **fixa** que só gira para o carro (não é câmera de perseguição).

### Parâmetros provisórios
| Parâmetro | Valor | Nota |
|-----------|------:|------|
| Massa | 1200 kg | `ColliderMassProperties::Mass` |
| Rodas (x, z) | ±1,4 m; ±0,85 m | conexão a 0,3 m abaixo do centro |
| Raio / repouso da suspensão / curso | 0,35 / 0,3 / 0,2 m | |
| `suspension_stiffness` | 24,5 | por unidade de massa no Rapier (força × massa): ~0,1 m de afundamento estático |
| `suspension_compression` / `suspension_damping` | 2,5 / 3,5 | ~metade do amortecimento crítico (estimativa, não medida) |
| `friction_slip` / `side_friction_stiffness` | 1,5 / 1,0 | |
| `max_suspension_force` | 20 000 | |
| Motor / ré por roda traseira | 2000 / 1200 N | |
| Freio por roda | 40 N·s por passo | unidade do `brake` do Rapier (impulso máximo) |
| Esterço máximo | 0,45 rad | aplicado de uma vez (sem rampa) |

## RL005-01: compatibilidade (Medido no Chrome; Safari informado pelo responsável humano)
- Build WASM WebGL2 compila (`./web/build.sh webgl2` e `webgl2 bench`, saída 0).
- Chrome 159.0.8154.108: `INITIALIZING → READY` (1499 ms até `init()`, READY em 5302 ms na primeira carga; 263–711 ms nas seguintes), cena renderizada, adaptador `ANGLE (Apple, ANGLE Metal Renderer: Apple M5)`, backend `Gl`. Console: só os avisos já conhecidos de capacidades do WebGL2 (OIT, BackgroundMotionVectors, SSAO, Atmosphere); nenhum erro, nenhum aviso do Rapier.
- Nativo (`cargo build --locked --release`, Metal): roda 15 s sem pânico nem aviso. Precisou rodar fora do sandbox de comandos (dentro dele, "Unable to find a GPU").
- **Safari 27.3:** o responsável humano rodou e informou que funcionou perfeitamente (2026-12-18). Sem números, backend nem log registrados; aba oculta e métricas `physics_*` no Safari continuam não medidas.

![Chrome 159, build de produção, após W+A](2026-12-17-physics-spike-chrome.jpg)

## RL005-02: dependências e tamanho (Medido)
Dependência direta nova: `bevy_rapier3d = { version = "=0.37.0", default-features = false, features = ["dim3"] }`.

Features efetivas (`cargo tree --locked -e features`):
- `bevy_rapier3d`: só `dim3`.
- `rapier3d 0.36.1`: `default` → `std`, `alloc`, `dim3`, `f32`. Sem `parallel`, `simd8`, `debug-render` ou `enhanced-determinism`.
- `bevy_internal`: as mesmas 19 features de antes (o `bevy_rapier3d` pede `bevy` só com `std`). Nenhuma feature nova do Bevy.

Crates novos compilados para `wasm32` (`cargo tree -e normal --prefix none`, 333 → 363 linhas): `bevy_rapier3d`, `rapier3d`, `parry3d`, `nalgebra`, `nalgebra-macros`, `simba`, `wide`, `glamx`, `matrixmultiply`, `num-complex`, `num-integer`, `num-rational`, `num-derive`, `typenum`, `rawpointer`, `ena`, `rstar`, `heapless`, `hash32`, `ordered-float`, `stable_deref_trait`, `byteorder`, `profiling`, `profiling-procmacros`. O `Cargo.lock` também lista `glam` 0.30, 0.31 e 0.32 e `spade`/`robust`, que **não** são compilados (`cargo tree -i glam@0.30.10` vazio).

| Build | `.wasm` bruto | `.wasm` Brotli 11 | `redline.js` / Brotli |
|-------|--------------:|------------------:|----------------------:|
| Base produção (`c8022e0`, reconstruída) | 18.430.917 | 3.217.880 | 102.265 / 12.333 |
| RL-005 produção | 22.020.279 | 3.934.342 | 102.276 / 12.329 |
| **Diferença produção** | **+3.589.362 (+19,5%)** | **+716.462 (+22,3%)** | +11 / −4 |
| Base benchmark | 18.439.253 | 3.221.664 | — |
| RL-005 benchmark (final, com log por segundo) | 22.045.915 | 3.935.860 | 102.413 |

- A base reconstruída tem o mesmo tamanho bruto da RL-004 (18.430.917), o que confirma condições equivalentes.
- O orçamento hipotético de `.wasm` em Brotli (≤ 10 MB) continua folgado: 3,93 MB.
- Produção sem instrumentação: `redlineBench` e `"redline bench"` ausentes (`grep` = 0 no `.js` e no `.wasm`).

SHA-256 (produção RL-005): `redline_bg.wasm` `165ae13f2a5047d880f0c3ea7cb5706ac0ac70bc25d81c0544b740899ba0cbad`, `redline.js` `6d2375109978a1d7a4a2e0452e19534eb9b4eb720ec6e774cad80ed0b1fd54fc`. Benchmark final: `redline_bg.wasm` `60009d28bb56d33fcf25a31b75ecc06f8dba2f1451a717456e14ba7478c82da2`, `redline.js` `3e940a7c6dc248a80f905f83ccc1838387a14b27fe6f9f767a0db3cfadd21571`. Base produção: `redline_bg.wasm` `afe50d302496588034b5f1b02e39f1d2779857d891efaab34352207c55902340`. Base benchmark: `redline_bg.wasm` `9ea4a135fe7cf62058db0b6bd954a4e66d05eef9dbbc4d2bc5f952b942f9a440`.

## Testes headless (Medido, `cargo test --locked`)
Os testes rodam o mesmo `add_simulation` com `MinimalPlugins + TransformPlugin`, sem janela nem renderizador, e `TimeUpdateStrategy::ManualDuration` para fixar a duração de cada quadro. **Investigado antes de assumir:** o plugin com `default-features = false` funciona sem render e sem `AssetPlugin`. A entrada é roteirizada **por tick físico** (`Tick` incrementado em `FixedUpdate`) e as amostras são tiradas depois de `PhysicsSet::Writeback`.

Roteiro `drive`: 2 s parado, 2 s acelerando, 2 s acelerando com esterço à esquerda, 3 s de freio, 1 s solto, 3 s de S (ré).

| Teste | Resultado |
|-------|-----------|
| `chassis_rests_on_four_wheels` (RL005-03) | 3 s para assentar, janela de 10 s: velocidade derivada da pose **0**, velocidade angular **0**, deriva **0 m**, 4 rodas em contato, altura 0,8558 m (apoiado na suspensão, não na caixa) |
| `vehicle_accelerates_steers_brakes_and_reverses` | 6,61 m/s após 2 s de aceleração; guinada de +116,9° em 2 s com esterço à esquerda (11,18 m/s); o freio leva a 0,07 m/s em 1,47 s; −9,06 m/s após 3 s de ré; 4 rodas em contato do início ao fim |
| `chassis_collides_with_the_wall` | pico de 13,54 m/s contra a parede +X; frente do chassi chega a x = 29,500, face da parede em 29,5: sem atravessar; nenhum NaN |
| `same_inputs_give_same_result_at_30_60_144_fps` (RL005-04) | 768 ticks (12 s simulados) com quadros de 1/30, 1/60 e 1/144 s: posição final **idêntica** nos três (diferença 0,000 m em 16,99 m percorridos); máximo de 3, 2 e 1 ticks por quadro |
| `repeated_runs_are_identical` (RL005-05) | duas execuções no mesmo processo nativo: todas as amostras (pose, velocidades, contatos) iguais bit a bit |
| `long_frames_are_clamped_by_max_delta` | `Time<Virtual>::max_delta` padrão = 250 ms; um quadro de 2 s executa exatamente 16 ticks; o chassi continua parado e com 4 contatos |
| `brake_key_brakes_forward_and_reverses_when_stopped` | mapeamento de entrada (função pura) |

RL005-05 não exige igualdade entre WASM e nativo; isso não foi testado (D-18).

**Achado sobre a velocidade em repouso.** Com o chassi parado (pose idêntica bit a bit por 10 s), o componente `Velocity` informa **−0,0575 m/s vertical constante**, e `current_vehicle_speed` informa 0,0575 m/s. O Rapier calcula essa velocidade como `linvel().length()`, incluindo a componente vertical (`rapier3d-0.36.1/src/control/ray_cast_vehicle_controller.rs:417`). A componente horizontal e a angular são 0; o sinal (−0,057480365 em y) e a comparação com uma caixa comum no mesmo mundo (~1e-7) vieram de um teste de depuração ad hoc que **não ficou no repositório** (o teste versionado imprime só a norma). A causa provável é o impulso de suspensão aplicado antes do passo, que se cancela com a gravidade dentro dele; **a causa não foi confirmada**. Por isso o RL005-03 é medido pela pose. Pelo `Velocity` do Rapier, a velocidade total ficaria acima de 0,01 m/s.

## RL005-06: controle no navegador (Medido no Chrome)
Procedimento, com o build de benchmark (feature `bench`) que registra no console, uma vez por segundo, velocidade, posição, guinada, contatos e passos por quadro:
1. Clicar no canvas.
2. Teclas reais: 80 toques rápidos de W pelo Claude in Chrome (`isTrusted: true`) movem o carro (0,17 m/s; cada toque dura pouco).
3. Teclas mantidas: eventos `KeyboardEvent` sintéticos despachados no canvas (`isTrusted: false`), que o `bevy_winit` aceita. A ferramenta não consegue manter uma tecla real pressionada.

Trecho do log (sequência W+A 2,5 s → S 1,2 s → W+D 2,5 s → S 2,5 s):

| t (s) | velocidade (m/s) | x, z (m) | guinada | contatos |
|------:|-----------------:|---------:|--------:|---------:|
| 3,0 | 0,34 | 0,03, −0,01 | 0,2° | 4 |
| 5,0 | 6,16 | 4,86, −4,35 | 59,1° | 4 |
| 7,1 | 0,94 | 5,57, −10,18 | 82,6° | 4 |
| 9,1 | 6,66 | 11,49, −14,57 | 15,0° | 4 |
| 11,1 | −1,93 | 13,88, −14,81 | 8,3° | 4 |

Acelera, vira à esquerda (guinada cresce) e à direita (decresce), freia e dá ré. **Não verificado:** dirigir com teclado físico mantido por uma pessoa (Chrome e Safari).

## RL005-07: recuperação após suspensão (parcial)
- **Aba oculta: não executada.** Ao abrir outra aba pela extensão, a aba do jogo não chegou a ficar oculta (`visibilitychange` não disparou). Pendente do responsável humano no Chrome e no Safari.
- **CPU 4x (DevTools): não executada.** A extensão não tem acesso ao throttling do DevTools. Pendente do responsável humano, só no Chrome.
- **Substitutos executados no Chrome (Medido):**
  - **Trava de 5 s da thread principal** (laço ocupado em JS), com o carro em ponto morto a 2,66 m/s. O quadro seguinte executou **16 passos** (limite de `max_delta` = 250 ms); o carro avançou só 2,37 m no intervalo; altura e contatos inalterados; nada explodiu. Os 4,75 s restantes foram descartados, como esperado.
  - **Quadros lentos:** +60 ms ocupados por quadro durante 6 s, com W+A mantidos. De 64 a 68 passos por segundo (o acumulador compensa); no máximo 4 passos por quadro; altura entre 0,852 e 0,856 m; 4 contatos; o carro chegou a 10,6 m/s em curva sem perder o controle.
- **Repouso (RL005-03):** medido pela pose, não pelo `Velocity` do Rapier (ver o achado acima). Essa leitura do critério precisa de aprovação humana.
- Conclusão provisória: com `max_delta` = 250 ms, um retorno de aba oculta se comporta como a trava de 5 s (até 16 passos e depois normal). A confirmação real depende do teste humano.

## RL005-08: desempenho (Medido no Chrome, 2 execuções)
Feature `bench`: tempo de parede de `physics_begin` (antes de `PhysicsSet::SyncBackend`) até `physics_end` (depois de `PhysicsSet::Writeback`) em cada passo fixo, e a soma por quadro. Mesma janela de 30 s após 5 s de aquecimento. Canvas 2560×1440 (DPR 2).

| Execução | Frame time p50 / p95 / p99 / máx (ms) | Passos | Física por passo p50 / p95 / máx (ms) | Física por quadro p50 / p95 / p99 / máx (ms) | Memória linear |
|----------|------|------:|------|------|------:|
| Parado (cache quente) | 16,7 / 17,7 / 18,2 / 20,1 | 1919 | 0,1 / 0,2 / 0,3 | 0,1 / 0,2 / 0,3 / 0,3 | 27,7 MB |
| Dirigindo com curvas e freio | 16,7 / 17,8 / 18,2 / 27,0 | 1919 | 0,1 / 0,2 / 1,5 | 0,1 / 0,2 / 0,3 / 1,5 | 27,7 MB |

- **p95 de física por quadro: 0,2 ms**, contra a hipótese de 3 ms do orçamento. O frame time continua no teto do vsync, como na base (RL-004).
- **Limites da medição:** `physics_begin` e `apply_input` não têm ordem entre si, então o mapeamento de entrada (desprezível) pode cair dentro da medição; `physics_frame_*` conta quadros sem passo como 0, o que puxa a mediana para baixo acima de 64 FPS (sem efeito a 60 Hz); sem passos registrados, o resumo por passo repete o por quadro (caso não ocorrido).
- **Resolução:** o `performance.now()` do Chrome sem isolamento de origem é arredondado a 0,1 ms. Os valores estão no limite da resolução e servem só como ordem de grandeza (uma caixa, quatro paredes, um veículo). No Safari o arredondamento é mais grosso (não medido).
- Memória linear: 27,7 MB; a base RL-003/RL-004 mediu 26,6 MB.
- **Não verificado:** Safari; cena representativa (pista com malha de colisão, vários carros); CPU mais fraca que o M5.

## RL005-09: recomendação (proposta; decisão humana)
- **D-02 (Rapier é a física): recomendar ACEITAR para o M1, com ressalvas.**
  - Compila e roda em WASM WebGL2 com uma única feature.
  - +0,72 MB em Brotli.
  - Física bem abaixo de 1 ms por quadro nesta cena.
  - Determinístico no mesmo binário.
  - **Ressalvas:**
    - Safari só informado pelo responsável humano, sem métricas.
    - Medição em cena trivial.
    - Upgrades do Bevy ficam dependentes do `bevy_rapier3d`.
- **D-06 (passo fixo com renderização independente): recomendar ACEITAR a forma.**
  - 64 Hz (`Time<Fixed>`) com `TimestepMode::Fixed` sincronizado e `in_fixed_schedule`.
  - Limite de passos por quadro via `Time<Virtual>::max_delta` (250 ms → 16 passos).
  - Sem interpolação de transform: a 60 Hz o visual mostra 1 ou 2 passos por quadro. O serrilhado não foi avaliado; se aparecer na RL-006, existem `TimestepMode::Interpolated` e `TransformInterpolation`, mas não foram testados.
  - Pendentes: aba oculta real e CPU 4x.
- **Limitações do controlador raycast relevantes para D-05:**
  1. **Pneu sem curva de escorregamento.** Só existem `friction_slip` (limite proporcional à força da suspensão) e `side_friction_stiffness`. Não há modelo de deriva, de carga nem de superfície.
  2. **Sem resistência ao rolamento ou arrasto.** Sem acelerador nem freio, o carro rola indefinidamente (2,66 m/s constantes no log); o impulso padrão de rolamento é 0. A resistência teria de ser do REDLINE.
  3. **Sem motor, câmbio ou diferencial.** `engine_force` é uma força por roda.
  4. **O freio é um impulso máximo por passo** (N·s), dependente do `dt`. Ao mudar a frequência da física, os parâmetros de freio mudam de significado.
  5. **O chassi só acorda com `engine_force > 0`** (`ray_cast_vehicle_controller.rs:442`). Ré partindo do repouso com o corpo dormindo não funciona; o spike desliga o sono do chassi.
  6. **`current_vehicle_speed` inclui a componente vertical** e mostra 0,0575 m/s em repouso (achado acima).
  7. **Os impulsos usam o `dt` do passo anterior:** `update_vehicle_controllers` lê `integration_parameters.dt` (`bevy_rapier3d-0.37.0/src/plugin/systems/vehicle_controller.rs:158`), que só é atribuído dentro do passo; no primeiro tick vale o `dt` padrão do Rapier. Só é adequado com passo fixo.
  8. **Esterço instantâneo.** Fica a cargo da RL-006 (rampa e sensibilidade à velocidade).

## Roteiro pendente para o responsável humano
1. Servir `dist/` (`python3 -m http.server 8080 --bind 127.0.0.1 -d dist`).
2. **Safari 27.3:** abrir `/rl005/webgl2/` e confirmar READY e a cena; dirigir com W/A/S/D: acelerar, virar para os dois lados, frear, dar ré, bater na parede.
3. Abrir `/rl005/webgl2-bench/?bench`; esperar o JSON no rodapé (35 s) e copiar os campos `physics_*`.
4. **Chrome e Safari:** no build de benchmark, acelerar, soltar (o carro segue rolando), trocar de aba por 60 s e voltar. No console, o log `redline vehicle` deve mostrar `max_steps_per_frame` ≤ 16, `y ≈ 0,856` e `contacts=4`.
5. **Só no Chrome:** DevTools → Performance → CPU 4x slowdown; dirigir 30 s e conferir o mesmo log.
