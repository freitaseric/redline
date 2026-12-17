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
Pequena e unidirecional quando possível: JS inicia o runtime e recebe `ready`, `progress` e `fatal_error`. Nada de chamadas por frame.

## Layout de código planejado (criado só em RL-002)
```
Cargo.toml   # um crate
src/         # plugins Bevy por área: vehicle, camera, input, telemetry
web/         # index.html, loader, manifest, service worker
assets/      # só approved/ vai para o build
```

## Comunicação interna
Plugins Bevy com recursos e mensagens. Sem camada de abstração sobre a engine: se Bevy for rejeitado, o spike é pequeno o bastante para ser refeito.
