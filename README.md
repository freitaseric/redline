# REDLINE

Jogo de corrida 3D arcade/simcade, **Web-first**, distribuído como PWA.

**Estado:** protótipo inicial. Há uma cena 3D em Bevy que roda nativa e no navegador (WebGL2) com um spike de física (Rapier, veículo raycast dirigível por teclado, RL-005), ainda sem gameplay nem PWA. A stack segue hipótese até a validação em [DECISIONS](docs/DECISIONS.md).

Build web: `./web/build.sh` (requer `wasm-bindgen` e `wasm-opt`; ver [TDD](docs/TDD.md)). Servir: `python3 -m http.server 8080 --bind 127.0.0.1 -d dist`.

| Para | Leia |
|------|------|
| Produto | [VISION](docs/VISION.md), [GDD](docs/GDD.md), [ROADMAP](docs/ROADMAP.md) |
| Engenharia | [ARCHITECTURE](docs/ARCHITECTURE.md), [TDD](docs/TDD.md), [DECISIONS](docs/DECISIONS.md) |
| Web | [WEB_PLATFORM](docs/WEB_PLATFORM.md), [PWA_STRATEGY](docs/PWA_STRATEGY.md), [PERFORMANCE_BUDGET](docs/PERFORMANCE_BUDGET.md) |
| Arte | [ART_BIBLE](docs/ART_BIBLE.md), [ASSET_PIPELINE](docs/ASSET_PIPELINE.md) |
| Agentes | [AGENTS.md](AGENTS.md), [AGENT_WORKFLOW](docs/AGENT_WORKFLOW.md) |

Tarefas em `tasks/`; validação: `ruby .agents/validate_tasks.rb`.
