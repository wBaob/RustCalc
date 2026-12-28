# Подпись и менеджеры пакетов

Workflow выпуска умеет подписывать исполняемые файлы и публиковать каждую новую версию в winget и Scoop. Каждая часть включается, как только задан её секрет, а до этого пропускается. Эти шаги делает владелец репозитория: они создают учётные записи, принимают условия и открывают pull request от его имени.

## Подпись через SignPath (бесплатно для open source)

На неподписанный EXE SmartScreen предупреждает о неизвестном издателе. SignPath Foundation бесплатно подписывает open-source проекты своим сертификатом.

1. Подайте заявку на бесплатный open-source план на [signpath.org](https://signpath.org), указав ссылку на репозиторий. Там проверят лицензию (MIT) и проект.
2. После одобрения в веб-интерфейсе SignPath:
   - Добавьте готовую trusted build system **GitHub.com** и привяжите её к проекту RustCalc.
   - Создайте artifact configuration: корень ZIP, в нём два portable EXE, `calculator-gui.exe` и `calculator.exe`, подпись Authenticode.
   - Запишите ID организации, slug проекта и slug политики подписи (обычно `release-signing`).
   - Создайте CI-пользователя с правом отправки запросов и скопируйте его API-токен.
3. В GitHub, **Settings → Secrets and variables → Actions**:
   - секрет `SIGNPATH_API_TOKEN` — API-токен;
   - переменные `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_SIGNING_POLICY_SLUG`.
4. SignPath Foundation просит указать на странице проекта, что подпись предоставлена SignPath.io с сертификатом SignPath Foundation, и завести короткую политику подписи. Добавьте в README то, что попросят в письме об одобрении.

Следующий выпуск дождётся, пока SignPath подпишет оба EXE, и только потом опубликует их. Первое время SmartScreen ещё может предупреждать, пока сертификат набирает репутацию.

Платная альтернатива — Azure Artifact Signing (бывший Trusted Signing) от Microsoft: нужна подписка Azure и проверка личности.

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
