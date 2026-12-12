# QCM Assistant (`qcm.exe`)

Overlay flottant minimaliste **Liquid Glass** (Tauri v2 + WebView2) adapté pour **Windows** : un simple rond transparent toujours au premier plan qui capture l'écran au clic et affiche la réponse à droite via **Antigravity CLI (`agy`)**.

## Fonctionnalités

- **Visuel minimaliste Liquid Glass** : rond discret de 28×28 px sur fond 100 % transparent, sans bordure ni barre de titre, déplaçable librement à la souris.
- **Clic sur le rond** : masque temporairement l'overlay, capture tout l'écran, envoie l'image à `agy`, puis affiche uniquement la réponse juste à droite du rond.
- **Glisser le rond** : déplace l'overlay où tu veux sur l'écran.
- **`Alt + Espace`** : affiche ou masque instantanément le rond.
- **`Ctrl + M`** *(quand le rond est affiché à l'écran)* : ouvre la **page de configuration** :
  - Choix du **modèle IA** (chargé dynamiquement depuis `agy models`).
  - Choix du **niveau d'effort** (`Low`, `Medium`, `High`, `XHigh`, `Max`).
  - **Couleur du texte** de réponse (`Noir` par défaut, ou `Blanc` pour fonds sombres).
  - Option **Surveillance presse-papiers auto** (`Ctrl+C` / `Win+Shift+S`).
  - Bouton **Compte** pour se connecter à son compte Google via `agy`.
  - **Sauvegarde automatique** dans `~/.qcm_agy_config.json` pour toutes les prochaines utilisations.
- **Clic droit sur le rond** : menu rapide (`Configuration`, `Effacer la réponse`, `Quitter`).

## Prérequis

1. Avoir **Antigravity CLI (`agy`)** installé sur Windows.
2. Être connecté à son **compte Google** dans `agy` (via un terminal `agy` ou le bouton **Compte** dans `Ctrl+M`).

## Compiler `qcm.exe` (Windows)

```powershell
cargo build --release --manifest-path src-tauri/Cargo.toml
```

Le binaire autonome est généré dans `src-tauri/target/release/qcm.exe` (et compilé automatiquement via GitHub Actions dans `.github/workflows/release.yml`).
