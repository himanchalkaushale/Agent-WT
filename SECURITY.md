# Security Policy

## Supported versions

agentwt is early software (0.1.x). Security fixes are applied to the latest
release only.

| Version | Supported |
| ------- | --------- |
| 0.1.x   | Yes       |
| < 0.1   | No        |

## Reporting a vulnerability

Please do not open a public issue for security vulnerabilities.

Use GitHub's private vulnerability reporting instead: go to the repository's
**Security** tab and choose **Report a vulnerability**. If that option is not
available, contact the maintainer through their
[GitHub profile](https://github.com/himanchalkaushale) and ask for a private
channel, without including exploit details in public.

Please include:

- The agentwt version (`agentwt --version`) and your operating system.
- Steps to reproduce, or a minimal proof of concept.
- The impact you believe the issue has.

You can expect an acknowledgement within a few days. Once a fix is ready, it
will be released and credited to you unless you prefer to remain anonymous.

## Security model notes

- agentwt runs locally and operates on your own Git repositories. It does not
  read or store credentials for coding agents; each agent CLI uses its own
  authentication.
- The local web dashboard (`agentwt serve`) binds to `127.0.0.1` by default
  and requires a per-process access token, sent in the `X-Agentwt-Token`
  header, for API calls. Treat dashboard URLs containing a token as
  credentials: do not share them, and prefer the generated random token over
  a fixed `--token` value.
- agentwt refuses destructive operations such as cleanup of unmerged
  branches unless explicitly authorized. If you find a way to make it delete
  or overwrite work without that authorization, that is a security issue and
  we want to hear about it privately.
