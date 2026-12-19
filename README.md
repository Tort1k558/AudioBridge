<div align="center">
  <img src="assets/avatar.png" width="92" alt="">
  <h1>AudioBridge</h1>
  <p><strong>Слушайте музыку тихо. Передавайте её друзьям громко.</strong><br>
  Микрофон и звук выбранных приложений — в одном голосовом канале.</p>
  <p><a href="https://github.com/Tort1k558/AudioBridge/releases/tag/v2.0.0-alpha.2"><img alt="2.0 Alpha 2" src="https://img.shields.io/badge/2.0-Alpha%202-60e3ba?style=flat-square"></a>
  <img alt="Windows 11 x64" src="https://img.shields.io/badge/Windows-11%20x64-2767bc?style=flat-square">
  <a href="https://github.com/Tort1k558/AudioBridge/actions/workflows/windows.yml"><img alt="Windows CI" src="https://github.com/Tort1k558/AudioBridge/actions/workflows/windows.yml/badge.svg?branch=main"></a></p>
  <p><strong><a href="https://github.com/Tort1k558/AudioBridge/releases/download/v2.0.0-alpha.2/AudioBridge-2.0.0-alpha.2-win-x64-setup.exe">Скачать для Windows</a></strong> · <a href="https://github.com/Tort1k558/AudioBridge/releases/download/v2.0.0-alpha.2/AudioBridge-2.0.0-alpha.2-win-x64-portable.zip">Portable ZIP</a> · <a href="https://github.com/Tort1k558/AudioBridge/releases">Все версии</a> · <a href="https://tort1k558.github.io/AudioBridge/">Сайт</a> · <a href="README.en.md">English</a></p>
</div>

## Первый запуск

1. **Установите [VB-CABLE](https://vb-audio.com/Cable/)**, если его ещё нет. Скачайте Windows ZIP, распакуйте целиком, запустите установщик драйвера от имени администратора и перезагрузите ПК. Наушники оставьте выходом Windows.
2. **[Установите AudioBridge](https://github.com/Tort1k558/AudioBridge/releases/download/v2.0.0-alpha.2/AudioBridge-2.0.0-alpha.2-win-x64-setup.exe)** и откройте из меню «Пуск». Или распакуйте [переносную версию](https://github.com/Tort1k558/AudioBridge/releases/download/v2.0.0-alpha.2/AudioBridge-2.0.0-alpha.2-win-x64-portable.zip) и запустите `AudioBridge.exe`. Собирать из исходников не нужно.
3. **Включите музыку**, выберите плеер или браузер в списке. Чтобы говорить одновременно, включите **Мой голос** и выберите физический микрофон.
4. **Нажмите «Передавать звук».** В игре или Discord оставьте микрофон «По умолчанию». Если чат уже открыт и звук не появился, выберите **CABLE Output** вручную.

> По умолчанию AudioBridge временно меняет системный микрофон для всех приложений, использующих стандартный вход. При штатной остановке возвращает прежнее устройство, если вы не переключили его сами. Для передачи только в одну игру снимите галочку и выберите **CABLE Output** в самой игре.

<div align="center">
  <img src="docs/mixer.png" alt="Два источника музыки с отдельными уровнями для наушников и голосового чата" width="460">
</div>

## Что можно настроить

| Задача | Как сделать |
| --- | --- |
| Слышать музыку тише друзей | Поставьте «Слышу я» на 20%, «Слышат друзья» на 75%. |
| Проверить микс до звонка | «Проверить звук» записывает 4 секунды в память и проигрывает их без передачи. |
| Не перекрикивать музыку | Включите «Мой голос» и приглушение во время речи. Лимитер работает автоматически. |
| Управлять из игры | **Ctrl + Alt + M** — передача, **Ctrl + Alt + V** — голос. Кнопка «В трей» скрывает окно. |
| Перенести настройки | «Настройки → Экспорт / Импорт». На другом ПК проверьте микрофон и пути приложений. |

## Если не слышно

<details>
<summary>Приложения нет в списке или шкала не движется</summary>

Запустите воспроизведение и дождитесь обновления списка. Проверьте громкость плеера и переключатель канала. Выбирается приложение, не отдельная вкладка. Не добавляйте сам голосовой чат — собеседники могут услышать эхо.
</details>

<details>
<summary>Шкала движется, но друзья слышат только голос</summary>

Проверьте **устройство ввода** в чате: нужен **CABLE Output**, не физический микрофон. Если чат подавляет музыку как шум, проверьте его настройки шумоподавления. Для голоса вместе с музыкой выберите физический микрофон внутри AudioBridge.
</details>

<details>
<summary>Музыка слышна даже после остановки</summary>

В микшере Windows верните плееру выход «По умолчанию», а для системы выберите наушники или колонки. Если другая программа отправляет звук прямо в CABLE Input, AudioBridge не управляет этим потоком.
</details>

<details>
<summary>Почему «Слышу я» начинается с 5%?</summary>

При нуле Windows отключает и захват. AudioBridge временно меняет громкость сессии и компенсирует её в миксе. При изменении уровня или подключении источника возможна короткая пауза. После аварийного закрытия проверьте системный микрофон и громкость приложений.
</details>

## Обновление и удаление

Остановите передачу, закройте окно и запустите новый установщик. Для Portable замените EXE. Установленную версию удаляйте через «Параметры → Приложения», Portable — удалением распакованной папки. Настройки остаются в `%LOCALAPPDATA%\AudioBridge\settings.json`. VB-CABLE удаляется отдельно.

## Для разработчиков

Rust · egui · WASAPI Process Loopback · стереомикс 48 кГц float32. Интерфейс пока на русском. Для сборки нужны Rust stable x64 MSVC, Visual Studio Build Tools с C++ и Windows SDK.

```powershell
cargo test --release --locked
cargo build --release --locked
.\target\release\audiobridge.exe
```

Для упаковки установите Inno Setup 6 с русским языковым файлом и запустите `.\packaging\release.ps1`. Установщик, ZIP и SHA-256 появятся в `dist\release`.

[История изменений](CHANGELOG.md) · [Сообщить об ошибке](https://github.com/Tort1k558/AudioBridge/issues/new/choose) · [Предложить улучшение](https://github.com/Tort1k558/AudioBridge/issues/new?template=feature.md)
