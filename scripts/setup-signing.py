"""One-time setup. Keep each private key only in its repository's Actions secrets."""
import subprocess
import sys

repo = sys.argv[1]
key_name = "COLLECTOR_SIGNING_KEY"
if key_name in subprocess.check_output(
    ["gh", "secret", "list", "-R", repo, "--json", "name", "--jq", ".[].name"], text=True
).splitlines():
    sys.exit(f"{repo}: {key_name} already exists. Refusing to replace it.")
pem = subprocess.check_output(["openssl", "genpkey", "-algorithm", "ED25519"])
public = subprocess.check_output(["openssl", "pkey", "-pubout", "-outform", "DER"], input=pem)
if public[:-32] != bytes.fromhex("302a300506032b6570032100"):
    sys.exit("Unexpected Ed25519 encoding")
subprocess.run(["gh", "secret", "set", key_name, "-R", repo], input=pem, check=True)
print(repo, public[-32:].hex())
