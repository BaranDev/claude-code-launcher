# Contributing

Issues and pull requests are welcome.

- Keep the launcher on the Python standard library, so it runs anywhere Python does.
- Test on the platforms you touch. On Linux, `python3 tests/smoke_linux.py` drives the whole flow in a pseudo terminal with a fake chat history and a stub `claude`.
- If you change the intro, regenerate the README animation with `python tools/render-demo.py`.
- Pull requests target `main` and need the CI checks to pass.
