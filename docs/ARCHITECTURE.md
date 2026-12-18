# Arquitetura (proposta, não validada)

```
┌─ Web Application Layer (HTML + TS/JS mínimo) ───────────────┐
│ detecção de recursos · escolha do build · loader/progresso  │
│ erros de boot · manifest · Service Worker · atualização     │
└──────────────┬──────────────────────────────────────────────┘
               │ fronteira estreita (wasm-bindgen)
┌─ Game Runtime Layer (Rust + Bevy, se aprovado) ─────────────┐
│ loop · física · gameplay · input · áudio · render · assets  │
└──────────────┬──────────────────────────────────────────────┘
               │ HTTP (URLs versionadas)
┌─ Asset Delivery Layer (build + convenções, não um serviço) ─┐
│ otimização · compressão · hash · manifesto · cache          │
└─────────────────────────────────────────────────────────────┘
```

## Por que separar
- **Web:** precisa rodar antes do WASM existir (falha de download, navegador sem suporte, escolha de backend gráfico, que é decidida em tempo de build: D-03) e sobreviver a ele (Service Worker).
- **Runtime:** não conhece cache nem instalação; assim também roda nativo para profiling.
- **Assets:** ciclo de versão diferente do código; é processo de build, não código de runtime.

## Fronteira JS ↔ WASM
Pequena e unidirecional quando possível: JS inicia o runtime e recebe `ready`, `progress` e `fatal_error`. Nada de chamadas por frame. A telemetria de dirigibilidade (D-24, RL-006) é a exceção controlada: o runtime chama `redlineTelemetry` a 4 Hz, só na feature `telemetry`; o benchmark (`bench`) segue com o seu próprio canal: `redlineBench` uma vez e `redlineBenchProgress` a 1 Hz (RL-010).

## Layout de código
Estado atual (RL-006, implementado; um único crate, sem dividir):
```
Cargo.toml   # um crate
src/
  data/vehicle_prototype.ron   # parâmetros provisórios (D-23), via include_str!
  physics.rs                   # mundo e passo fixo (D-06)
  vehicle.rs                   # parâmetros, dinâmica, máquina de marcha, resistência
  input.rs                     # teclado, gamepad e foco
  track.rs                     # pista de testes em primitivas
  testkit.rs, experiments.rs   # só em testes: harness headless e experimentos E1 a E8
  camera.rs                    # câmera de acompanhamento, um passo por tick fixo
  telemetry.rs                 # feature telemetry (D-24), 4 Hz
  bench.rs                     # feature bench: só desempenho (o registro do veículo foi para a telemetria)
  web.rs                       # chamadas do runtime para a página
web/         # index.html (loader) e telemetry.html (painel, injetado só nas variantes telemetry por web/build.sh); manifest, pwa.html, sw.js e icons.py (PWA, só no build sem extras)
assets/      # só approved/ vai para o build
```
A divisão em módulos é de organização; não cria camada de abstração sobre a engine.

## Comunicação interna
Plugins Bevy com recursos e mensagens. Sem camada de abstração sobre a engine: se Bevy for rejeitado, o spike é pequeno o bastante para ser refeito.
