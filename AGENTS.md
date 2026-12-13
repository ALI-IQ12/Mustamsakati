# Mustamsakati builds

- Run all builds for this project on GitHub Actions only. Do not compile or package the app in the local workspace, even as a fallback.
- Use the Mustamsakati Android workflow in `.github/workflows/mustamsakati-android.yml` for the automated checks and APK. A push that changes the app on `main` triggers it. It can also be started manually from Actions.
- Share the specific GitHub Actions run URL with the user. Do not report a build as complete until GitHub confirms success.
- Keep signing keys and personal documents out of commits and artifacts.
