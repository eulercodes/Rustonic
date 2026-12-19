# Security policy

## Supported versions

Rustonic is pre-alpha. Only the latest commit on `main` receives security fixes.

## Reporting a vulnerability

Please do not open a public issue for security problems. Use GitHub's private reporting instead:

**Security tab → Report a vulnerability** on https://github.com/eulercodes/Rustonic

Include what you found, how to reproduce it, and the impact you expect. You will get a first reply within 7 days.

## Plugins and trust

Plugins are native code that runs with the same permissions as Rustonic. Only load plugins from sources you trust. Rustonic scans plugins in a separate process so that a crash does not take down the application, but this is crash isolation, not a security sandbox.

Problems that are in scope include memory-safety bugs in Rustonic itself, unsafe handling of project files, and unsafe handling of the plugin database. Bugs inside a third-party plugin should go to that plugin's vendor.
