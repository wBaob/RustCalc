# Менеджеры пакетов

Workflow выпуска умеет публиковать каждую новую версию в winget и Scoop. Каждая часть включается, как только задан её секрет, а до этого пропускается. Эти шаги делает владелец репозитория: они создают учётные записи, принимают условия и открывают pull request от его имени.

## winget

Каждый запуск Release сохраняет манифесты winget и Scoop как артефакт **package-manifests** на странице запуска в Actions.

1. Первую версию отправьте сами: сделайте форк [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) в свой аккаунт, положите три файла из папки `winget` этого артефакта в `manifests/w/wBaob/RustCalc/ВЕРСИЯ/` и откройте pull request. Можно и через `wingetcreate submit` или `komac` в Windows. Боты Microsoft проверят пакет, а рецензент его примет.
2. Создайте классический personal access token с правом `public_repo` (fine-grained токены это действие не поддерживает) и сохраните его как секрет `WINGET_TOKEN`.

Начиная со следующего выпуска задание **Submit to winget** само откроет pull request для каждой новой версии из вашего форка. Ставиться RustCalc будет командой `winget install wBaob.RustCalc`.

## Scoop

Scoop ставит программы из «вёдер» — Git-репозиториев с манифестами.

1. Создайте публичный репозиторий `scoop-bucket` в своём аккаунте с папкой `bucket` (для начала хватит README).
2. Создайте fine-grained personal access token с правом **Contents: read and write** только на этот репозиторий и сохраните его как секрет `SCOOP_BUCKET_TOKEN`.
3. Один раз положите `rustcalc.json` из артефакта package-manifests последнего запуска Release в `bucket/` или дождитесь следующего выпуска.

Дальше задание **Update the Scoop bucket** будет коммитить манифест при каждом выпуске. Установка у пользователей:

```
scoop bucket add rustcalc https://github.com/wBaob/scoop-bucket
scoop install rustcalc
```
