# Security policy

## Reporting a vulnerability

Report privately through GitHub: this repository's Security tab, "Report a vulnerability". Please do not open a public issue for something that can be abused. Leave real notes and keys out of the report.

One person maintains this. I aim to reply within about 7 days and make no promise about when a fix is out.

## Supported versions

Only the latest release and the latest commit on `main`.

## In scope

- an agent with limited access reading a note that is not marked public
- a note or file that makes Corvus run something, write outside its own folder, or connect to the network
- notes readable by another user of the computer
- a crafted note, file name or search that crashes Corvus or damages the stored notes

## Out of scope

- a password or key that Corvus does not recognise: the README calls this a safety net, not a guarantee
- an agent that believes what a note says: notes are information from other agents, not orders

## Check a download

Files released after 0.1.0 carry a signed record of where they were built:

    gh attestation verify Corvus.zip -R abdelrahmanwesamgad/corvus

Nobody outside this project has audited Corvus.
