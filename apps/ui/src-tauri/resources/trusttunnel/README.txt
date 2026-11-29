TrustTunnel bundled client
==========================

Upstream: https://github.com/TrustTunnel/TrustTunnelClient
Version: v1.3.0
License: Apache License 2.0 (see LICENSE)

Official release archive SHA-256 (as published by GitHub for the release):
- trusttunnel_client-v1.3.0-windows-x86_64.zip
  3c149e575fc3614cc184030b6a5188dc57f3d9c5cb91a264de6206d4416e5338
- trusttunnel_client-v1.3.0-windows-aarch64.zip
  4e1b0e02c806980e87f21f8d6e2f73da2376eb0cf748369a4e162ced38513571
- trusttunnel_client-v1.3.0-windows-i686.zip
  875b1e6e4bd000cb2cbd6db070b6c8ca4845a564ace1ce2cf7f7da627b88b455
- trusttunnel_client-v1.3.0-linux-x86_64.tar.gz
  99e764bb2c080f7a60c441b51ad75fa7ec00e6c8a80afe36030af37201ba32f7
- trusttunnel_client-v1.3.0-linux-aarch64.tar.gz
  837ec64520d546cdf8e7a327614589f64dc6c4f30e408e3788de7bfaef05b52b

SHA-256 of the extracted bundled executables (pinned in src/trusttunnel_runtime.rs):
- windows-x64/trusttunnel_client.exe
  ef91763c9ea5a38bb6aa09f817881af853813bf833f06612755aea428748cce9
- windows-arm64/trusttunnel_client.exe
  d1feab11bd248f9d2b49e3b3c2e24f3c4dbb0abc8937d1782a57f766b7368e40
- windows-x86/trusttunnel_client.exe
  474d69ca757b44ace0344485bb68f3e4688300f6271b2e99da5567e3bbd29a8a
- linux-x64/trusttunnel_client
  d543f9c826b5a3c445f59092b47bf15124b8113baa341f123eb8cee44d7ae3dc
- linux-arm64/trusttunnel_client
  ff58bb0ea1bbe1149902719c127521f570422b3641c52dee9ec397d35b2fa343

All five archives were checked against the upstream GitHub release digests.

Nimbo runs this client only for TrustTunnel (tt://) servers, with a single
authenticated SOCKS5 listener on 127.0.0.1 and no TUN listener, kill switch,
route or system DNS changes; Xray keeps the tunnel and routing. wintun.dll is
therefore not needed. The credential-bearing TOML is deleted as soon as the
client reports VPN_SS_CONNECTED (or fails).
