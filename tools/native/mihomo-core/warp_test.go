package mihomocore

import (
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/x509"
	"encoding/base64"
	"fmt"
	"strings"
	"testing"
)

// Use ephemeral test credentials. Parsing and shutdown must not contact a peer.
func TestManagedWarpMasque(t *testing.T) {
	stopTest(t)
	defer stopTest(t)
	key, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	private, err := x509.MarshalECPrivateKey(key)
	if err != nil {
		t.Fatal(err)
	}
	public, err := x509.MarshalPKIXPublicKey(&key.PublicKey)
	if err != nil {
		t.Fatal(err)
	}
	options := fmt.Sprintf("type: masque, server: 192.0.2.1, port: 443, ip: 172.16.0.2, mtu: 1280, udp: true, private-key: '%s', public-key: '%s'", base64.StdEncoding.EncodeToString(private), base64.StdEncoding.EncodeToString(public))
	source := strings.Replace(simpleConfig, "type: direct", options, 1)
	d, err := inspect(source)
	if err != nil {
		t.Fatal(err)
	}
	if issues := policy(d); len(issues) != 0 {
		t.Fatalf("MASQUE rejected: %+v", issues)
	}
	requireOK(t, call(t, "start", startFields(t, source)))
	requireOK(t, call(t, "stop", nil))
	bad, err := inspect(strings.Replace(source, options, options+", interface-name: forbidden", 1))
	if err != nil || len(policy(bad)) == 0 {
		t.Fatal("expected interface binding rejection")
	}
}
