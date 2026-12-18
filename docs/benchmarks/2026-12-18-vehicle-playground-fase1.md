# RL-006 fase 1: núcleo de dirigibilidade (relatório para o gate da D-05)

Data: 2026-12-18. Branch `task/RL-006-vehicle-playground`. Tudo abaixo foi medido por testes headless determinísticos (`cargo test --locked experiments:: -- --nocapture`, passo fixo de 64 Hz, 60 FPS simulados), exceto onde marcado. **Valores do protótipo são provisórios** (`src/data/vehicle_prototype.ron`).

## O que foi implementado
- Parâmetros em RON embutido (D-23), validados no parse (`hold >= engage`, campos desconhecidos rejeitados).
- Máquina de marcha Forward/Reverse (T1 a T14 e invariantes I1 a I6), motor com rampa assinada, freio em impulso por passo, resistência (rolamento + arrasto) como força limitada, direção com limite por velocidade e taxas.
- Entrada WASD/setas, pista de primitivas (reta de 100 m, skidpad, cones, degrau de 0,1 m, lombada de 8°, barreiras), câmera provisória de offset rígido (não é a câmera da fase 2).
- `src/bench.rs` não foi alterado.

## Critérios (medido)
Nota: RL006-02 é medido até o fim da reta de 100 m (v ≈ 20 m/s, 45% de `v_max`), não até 95% de `v_max`: a pista não comporta mais; a monotonicidade é checada em todo tick (nunca cai). T13 e T14 são os cenários A e B em `experiments.rs`, T1 a T12 são unitários em `vehicle.rs`; I6 é verificado por inspeção.
- RL006-01 repouso: 4 rodas em contato em todos os ticks a partir do toque do chassi (7 ticks após o spawn a 1,0 m) e durante os 10 s de observação, deriva 0, altura 0,8558 m. Velocidade vertical reportada pelo Rapier 0,057 m/s (offset do controlador, não movimento; nunca exibir).
- RL006-02 A: frear de 10/15/20 m/s até 1,0 m/s e soltar: desaceleração média 8,60 a 8,62 m/s² (limite teórico 8,53), nenhuma ré, marcha sempre Forward. Reprodutibilidade a 30/60/144 FPS: diferença final 0 m; repetição nativa idêntica bit a bit. Frame de 2 s gera 16 passos (limite).
- RL006-03 direção: razão E/D 1,000 (5 e 10 m/s) e 1,020 (15 m/s); ângulo da roda igual à curva; rolagem ≤ 2 graus.
- RL006-04 B: S segurado cruza o repouso, ré engata em 0,41 m/s (< 0,5), v_long só fica negativo depois; 3 s depois -4,9 m/s. Espelho (W) engata Forward em -0,41 m/s.
- RL006-07: 12 colisões com barreira (5 a 20 m/s, 0/±45°) com penetração máxima de canto +0,4 cm (limite 5 cm). Degrau e lombada atravessados sem capotar (inclinação máx. 9,8°), voltam a 4 rodas. Carro solto parado: na rampa de 8° rola para baixo (a resistência de 120 N é menor que a componente do peso), sem capotar nem torcer (up.y mín. 0,988); no degrau fica estável (0,15 m de deslocamento, 2,5° de arfagem).
- Achado: sem `SoftCcd` (0,3 m) a 10 m/s penetrava 8,4 cm apesar de `Ccd`. Adicionado ao chassi.

## Experimentos E1 a E8
- E1 coast: desaceleração 0,128 / 0,211 / 0,350 m/s² a 10/20/30 m/s, igual ao modelo (120 N + 0,35 v²). Sem pitch.
- E2 frenagem: pitch máx. 2,3°; 64,5% da carga na frente no pico.
- E3 skidpad (passo fixo): a_lat 3,5 / 9,3 / 13,9 m/s² a 5/10/15 m/s com esterço total (0,36 / 0,95 / 1,41 g); ângulo de deriva -10,6 / -6,6 / -4,0°. A 15 m/s os quatro pneus saturam (0,95 a 1,00).
- E4 degrau de esterço: yaw a 63% em 0,09 / 0,14 / 0,17 s, sobressinal ≤ 0,6%.
- E5 senoide a 10 m/s: a_lat máx. 9,3 m/s², rolagem 0,8°, sem perda de contato.
- E6 curva com acelerador: aliviar o acelerador não gera transferência longitudinal relevante (F-R +0,008); acelerar desloca -0,138 para trás.
- E7 grip por eixo a 12 m/s: 1,0/1,0 dá 0,95 g; 2,5/2,5 dá 1,19 g; 1,0/2,0 igual a 1,0/1,0 (o eixo dianteiro limita); 2,0/1,0 (frente com mais grip) entra em rodopio (v cai a 4 m/s, deriva -11°).
- E8 rigidez e CG: rigidez 12 dá rolagem 15°, 24,5 dá 0,9°, 40 dá 0,55°; a_lat quase inalterada. CG +0,3 m: rolagem 1,3° e transferência lateral 0,19 (vs 0,135); -0,3: 0,56° e 0,083.

## Limites do controlador observados
1. O limite de aderência é por roda, círculo de atrito: sem curva de deriva nem derrapagem de roda realista. Sobre-esterço só aparece com grip frontal > traseiro.
2. Rolagem atenuada pelo `roll_influence` fixo em 0,1: rigidez e CG mexem pouco na aderência lateral.
3. Aderência alta (1,4 g a 15 m/s) vem de `friction_slip` 1,5; é parâmetro, ajustável.
4. Chassi com `Sleeping::disabled()` (o Rapier só acorda o veículo com força positiva).

## Não verificado
- Safari 27.3 e Firefox: não testados. Safari 27.3 (informado pelo responsável): o build carregou, READY em 462 ms, sem erro no console; teclado e foco não informados. Chrome (Browser pane do app, ANGLE/Metal, Apple M5): build `webgl2` de produção carregou (READY em 532 ms), W acelera, A curva à esquerda, S freia; sem erro de console; `scrollY` 0. Eventos de teclado sintéticos apenas: troca de aba, perda de foco real, Cmd+R/Cmd+L/F5 **não verificados** (RL006-05 segue aberto).
- Telemetria HTML, câmera chase, jitter e desempenho (fase 2): não feitos. Nenhum benchmark de frame time foi rodado.
- Valores em ambiente headless nativo; o WASM não foi comparado numericamente (determinismo entre nativo e WASM não verificado).

## Tamanho do .wasm (produção, webgl2)
RL-005: 22.020.279 B. Agora: 22.061.805 B (+41.526 B, +0,19%), com `ron 0.12.3` e `serde 1.0.230`.

## Recomendação e decisão do gate
Recomendação era manter em validação ou aceitar com ressalvas: o controlador cumpre dirigibilidade simcade com parâmetros (aderência, esterço, freio, ré, colisão), mas limites 1 e 2 impedem sobre-esterço e rolagem expressivos. **Decisão do responsável humano (2026-12-18): D-05 aceita**, com os limites acima registrados em `docs/DECISIONS.md`.
Decisão pendente: em Reverse com v_long positivo, W troca para Forward (adotado) ou só trocar dentro da banda de parada.
