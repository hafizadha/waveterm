# WaveTerm Desktop

WaveTerm is a Linux music player with an ASCII interface, a floating vinyl mini-player, and Spotify Connect controls. It runs in Rust with SDL2. Spotify playback on this computer uses the official Web Playback SDK in a browser tab.

## Screenshots

![WaveTerm main app playing a demo track](docs/images/main-app.png)

![WaveTerm floating vinyl button](docs/images/floating-button.png)
![WaveTerm mini-player controls beside the floating button](docs/images/floating-controls.png)

## Build and run on Linux

WaveTerm uses Rust and SDL2. On Ubuntu or Debian, install the build dependencies and use a current stable Rust toolchain with Cargo. [Install Rust](https://www.rust-lang.org/tools/install)

```sh
sudo apt update
sudo apt install build-essential git pkg-config libsdl2-dev libxext-dev libsecret-1-0 xdg-utils
git clone https://github.com/hafizadha/waveterm.git
cd waveterm
cargo build --locked --release
./target/release/waveterm-desktop
```

The demo includes six short original instrumental tracks and works offline without a Spotify account. Run `./target/release/waveterm-desktop --demo` to open the app without loading a saved Spotify session.

## Connect Spotify

1. Sign in to the [Spotify Developer Dashboard](https://developer.spotify.com/dashboard) with your Spotify Premium account and create a personal app. Select **Web API** and **Web Playback SDK** if those choices appear. If a different Spotify account will sign in to WaveTerm, add that account in **User Management**. [Spotify access tiers](https://developer.spotify.com/personal/documentation/web-api/concepts/access-tiers)
2. Register this redirect URI exactly, including the path. [Spotify redirect URI requirements](https://developer.spotify.com/documentation/web-api/concepts/redirect_uri)

   ```text
   http://127.0.0.1:8787/callback
   ```

3. In WaveTerm, click **Connect Spotify**. Paste your app's **Client ID** and choose **Sign in with Spotify**. Approve access in the browser. WaveTerm uses PKCE and requires only the Client ID.
4. In the WaveTerm audio tab, choose **Enable audio** if prompted and allow protected content in Firefox. Keep the tab open while listening through WaveTerm. It can stay in the background.
5. Choose a track in WaveTerm. Press **D** to reopen the audio tab or select an active Spotify Connect device, such as your phone or the Spotify desktop app. With another device selected, you can close WaveTerm's audio tab.

Rust retrieves your playlists, library, queue, recent listening history, top tracks and search results from Spotify's Web API. [Spotify playback](https://developer.spotify.com/documentation/web-api/reference/start-a-users-playback) requires Premium and runs on the Spotify Connect device you choose. The [Spotify Web Playback SDK](https://developer.spotify.com/documentation/web-playback-sdk) makes WaveTerm a playback device on this computer. No tracks are saved. Device capabilities, content availability and playlist permissions depend on Spotify. Search and library views support paging with **+ More**. Some local files and podcast episodes are omitted. Selecting a song in a playlist or album starts that context. In other views, playback starts with up to 80 loaded songs beginning at the selected row.

The **[+]** beside Playlists creates a private playlist. Click **...** beside a song to add it to your queue or a playlist. The star toggles Liked Songs. When connected these actions change your real Spotify account. Use the account button at the top right to disconnect.

## Keyboard

| Key | Action |
| --- | --- |
| Space | Play or pause |
| Left / Right | Previous or next |
| Up / Down, Enter | Select a row and play or open it |
| 1 to 5 | Open a library view |
| / | Search |
| S, R, M | Shuffle, repeat, mute |
| D, L, N | Select device, like current track, create playlist |
| V, C | Change the decorative spectrum display, toggle CRT effect |
| F1, F5, F11 | Help, refresh, fullscreen |
| Esc, Ctrl+Q | Close a dialog, quit WaveTerm |

Scroll over the sidebar, song list or device list to browse. Click the progress bar or volume bar to set a value. The record, tonearm, cassette and spectrum are drawn from text. These animations are decorative and do not sample Spotify audio.

## Local data

WaveTerm uses the [authorization code flow with PKCE](https://developer.spotify.com/personal/documentation/web-api/concepts/authorization-code-pkce-flow). A temporary listener on 127.0.0.1 receives the OAuth callback during sign-in and closes after approval, cancellation or timeout. During live playback a second loopback listener on a random port serves the audio tab. It validates the origin and a random session key before passing a short-lived access token to the SDK. After you sign in, WaveTerm saves the refresh token in the Linux desktop keyring through libsecret. It never writes the token to the settings file. On launch, WaveTerm retrieves the saved session, requests a fresh access token, and opens the audio tab automatically. If the keyring is unavailable, the session works in memory only. Use the account button to check automatic sign-in status. **Disconnect Spotify** removes the saved session from this computer. The audio tab closes its Spotify connection when the desktop session ends. If Spotify expires or revokes authorization, sign in again. A temporary network failure does not erase the saved sign-in. The public Client ID, display preferences and demo collections are saved in the SDL preferences directory under WaveTerm/Desktop/settings.json. You can also supply the public ID with the optional SPOTIFY_CLIENT_ID environment variable.

## Tests

```sh
cargo test --locked --release
SDL_VIDEODRIVER=dummy SDL_AUDIODRIVER=dummy target/release/waveterm-desktop --self-test
node tests/controls.cjs  # Node.js 20 or later
```

Running the self-test without dummy drivers uses the native window system and briefly plays demo audio. It does not sign in or contact Spotify. The Rust tests need permission to bind a loopback socket. The Rust tests use local fixtures for Spotify data.

## Credits

The bundled IBM Plex Mono and VT323 typefaces have their licenses in assets. The demo music consists of six trimmed and faded excerpts from an original Sound sampler made for this project. All interface art is implemented in Rust. The launcher icon is a small rendering of text from the same code.

## If the browser does not open

Use **Copy sign-in link** in the waiting dialog and paste it into a browser on the same computer before the countdown ends. Keep the link private. If Spotify reports a redirect mismatch, check the callback address in step 2. Once connected, press **D** to refresh and choose your playback device.

## Playback controls

Local pause, resume, skip, previous, seek and volume commands go to the Web Playback SDK through a local connection. If the audio tab is unavailable to receive a command, WaveTerm falls back to the Web API. Queue additions, starting a playlist, shuffle, repeat and external devices use the Web API. Errors include the operation and HTTP status where available.

After updating, quit the old desktop process with Ctrl+Q, close its audio tab and reopen WaveTerm. The old tab cannot receive the updated controls. To test the browser interface with a simulated player from the source directory, run `node tests/controls.cjs` with Node 20 or newer.

## Floating player

Minimize WaveTerm to show an always-on-top ASCII vinyl record. It spins during playback and stops when paused. Click the vinyl to open a separate control panel alongside it. The vinyl stays anchored while you use the controls. Click **Open WaveTerm** to restore the full player, or **[-]** to hide the controls. Drag the vinyl to reposition it. Double-click it to restore WaveTerm, or restore from the dock. Press Esc or click another application to collapse the controls.

Type a song or artist in the expanded player and press Enter to play the first playable Spotify search match. Playback success collapses the panel. Errors stay visible in the panel. Quick search preserves the main library view. Demo mode searches the bundled demo tracks.

Press F1 for the Overlay ON/OFF, Remember ON/OFF and Reset position controls. Settings persist across restarts. The overlay defaults to enabled near the bottom-right of the current display. Ctrl+Q quits the entire player.

The vinyl uses a fixed-size SDL2 window and the X11 Shape extension (libXext). If shaped windows are unavailable, it uses a small black square. If the floating window cannot be created, the main player remains usable.
