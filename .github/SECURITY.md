# Security

Ferrux is at the design stage and should not be used in production. No version is
supported yet.

If you find a vulnerability, do not open a public issue. Report it to the maintainer
through the contact details on [their GitHub profile](https://github.com/alfanowski).

Of particular interest: anything that makes decoding a message panic, hang or allocate
without limit. The wire format is meant to refuse any malformed input.
