# Security

**Found a security problem?** Please report it privately:
[open a private report](https://github.com/PopBot/boowrite/security/advisories/new). Do not open a public issue.

Say what you did, what happened, and which version you use. This is a spare-time project, so a reply can take some days.

Only the **newest release** gets fixes.

## Good to know

| Question | Answer |
|---|---|
| When does it go online? | Only when you press **Download** for the AI models. They come from Hugging Face. |
| Are the models checked? | Yes. Each has a fixed SHA-256 checksum in the app. A file that differs is deleted. |
| Is the app scanned by Apple? | **No.** It is signed with BooWrite's own certificate, not one from Apple. |
| How do I check a download? | The [install script](scripts/install.sh) checks the checksum and the certificate for you. |
| Is the history encrypted? | **No.** Turn on FileVault to protect your whole disk. |
