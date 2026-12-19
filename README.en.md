<div align="center">
  <img src="assets/avatar.png" width="92" alt="">
  <h1>AudioBridge</h1>
  <p>Mix your voice and selected Windows apps into one virtual microphone.<br>
  Keep music quiet in your headphones without turning it down for friends.</p>
  <p><strong><a href="https://github.com/Tort1k558/AudioBridge/releases/download/v2.0.0-alpha.2/AudioBridge-2.0.0-alpha.2-win-x64-setup.exe">Download for Windows</a></strong> · <a href="https://github.com/Tort1k558/AudioBridge/releases/download/v2.0.0-alpha.2/AudioBridge-2.0.0-alpha.2-win-x64-portable.zip">Portable ZIP</a> · <a href="https://github.com/Tort1k558/AudioBridge/releases">Releases</a> · <a href="README.md">Русский</a></p>
</div>

**Windows 11 x64 · Alpha 2 · Russian app interface.** The installer supports English and Russian. VB-CABLE is a separate driver.

## First run

1. If needed, download the Windows driver from [VB-Audio](https://vb-audio.com/Cable/), extract the whole archive, run driver setup as administrator and reboot. Keep headphones or speakers as your Windows playback device.
2. Run the AudioBridge installer, or unzip the portable package and launch `AudioBridge.exe`.
3. Play music, then select the player or browser in AudioBridge. To talk over it, enable **Мой голос** (My voice) and choose your physical mic.
4. Press **Передавать звук** (Start sharing). Leave your game's microphone on **Default**, or explicitly select **CABLE Output** if it doesn't switch.

The checked box temporarily changes the default Windows input for all apps using that default. Normal stop restores the previous input unless you changed it manually. To route only to a game, uncheck the box and choose **CABLE Output** inside that game.

<p align="center"><img src="docs/mixer.png" width="440" alt="AudioBridge mixing two apps"></p>

| Control | Function |
| --- | --- |
| Слышу я / Слышат друзья | Headphone level / voice chat level |
| Проверить звук | Record four seconds in memory and play the mix locally |
| Остановить | Stop sharing |
| Ctrl + Alt + M / Ctrl + Alt + V | Toggle transmission / toggle voice |
| В трей | Hide the window in the system tray |

## Troubleshooting

- **No signal:** play audio in the app first. Capture covers the application, not a single browser tab. Keep the chat app out of the mix to avoid feedback.
- **Music continues after stop:** reset the player's output to Default in Windows Volume Mixer. Do not send playback directly to CABLE Input.
- **Local volume stops at 5%:** zero also silences Windows process capture. Changing levels or adding a source may briefly interrupt audio.
- **After an unexpected exit:** check the Windows default microphone and application volumes.

Close AudioBridge before updating. Rerun setup or replace the portable EXE. Settings stay in `%LOCALAPPDATA%\AudioBridge\settings.json`. Uninstall the setup edition in Windows Settings or remove the portable folder. VB-CABLE is managed separately.

## Build

Rust stable x64 MSVC, Visual Studio C++ Build Tools and Windows SDK. Run `cargo test --release --locked` and `cargo build --release --locked`. For packaging, install Inno Setup 6 with Russian messages and run `.\packaging\release.ps1`.

[Report an issue](https://github.com/Tort1k558/AudioBridge/issues/new/choose) · [Release history](https://github.com/Tort1k558/AudioBridge/releases)
