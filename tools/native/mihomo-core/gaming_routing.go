package mihomocore

import (
	"os"

	"github.com/metacubex/mihomo/component/geodata"
	"github.com/metacubex/mihomo/component/geodata/router"
	"github.com/metacubex/mihomo/config"
	C "github.com/metacubex/mihomo/constant"
	RC "github.com/metacubex/mihomo/rules/common"
	"github.com/metacubex/mihomo/tunnel"
)

// Use the bundled DAT explicitly: the global MMDB switch may be off after
// native parsing. Do not fetch a database or force DNS for domain-only flows.
type gamingIPRule struct {
	RC.Base
	matcher router.IPMatcher
}

func (r *gamingIPRule) RuleType() C.RuleType { return C.GEOIP }
func (r *gamingIPRule) Adapter() string      { return "DIRECT" }
func (r *gamingIPRule) Payload() string      { return "ru" }
func (r *gamingIPRule) Match(m *C.Metadata, _ C.RuleMatchHelper) (bool, string) {
	return m.DstIP.IsValid() && r.matcher.Match(m.DstIP), r.Adapter()
}

// Only mobile rule-mode sessions have the bundled GeoIP.dat and a
// provider-defined fallback. Never change the stored source or its mode.
func applyGamingRouting(cfg *config.Config) error {
	if cfg == nil || cfg.General == nil || cfg.General.Mode != tunnel.Rule {
		return problem("GAMING_REQUIRES_RULE_MODE", "mode", "Gaming requires rule mode")
	}
	if _, err := os.Stat(C.Path.GeoIP()); err != nil || !cfg.General.GeodataMode {
		return problem("GAMING_GEOIP_MISSING", "options.dataDir", "bundled Gaming GeoIP data unavailable")
	}
	ru, err := geodata.LoadGeoIPMatcher("ru")
	if err != nil {
		return problem("GAMING_GEOIP_INVALID", "options.dataDir", "cannot load Russian IP ranges")
	}
	at := len(cfg.Rules)
	for i, r := range cfg.Rules {
		if r.RuleType() == C.MATCH {
			if r.Adapter() == "REJECT" || r.Adapter() == "REJECT-DROP" {
				return nil
			}
			at = i
			break
		}
	}
	rules := make([]C.Rule, 0, len(cfg.Rules)+13)
	rules = append(rules, cfg.Rules[:at]...)
	for _, domain := range []string{"ru", "su", "xn--p1ai", "vk.com", "vkuser.net", "userapi.com", "yandex.net", "yastatic.net", "yandex.com", "ozonusercontent.com", "wbstatic.net", "tinkoff.com"} {
		rules = append(rules, RC.NewDomainSuffix(domain, "DIRECT"))
	}
	rules = append(rules, &gamingIPRule{matcher: ru})
	cfg.Rules = append(rules, cfg.Rules[at:]...)
	return enableRouteSniffing(cfg)
}
