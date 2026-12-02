"""Generation-2 must not depend on retired pricing or legacy HTTP composition."""
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]


class ResourceRetirementTests(unittest.TestCase):
    def source(self, name):
        return (ROOT / 'crates/mederium-desktop/src' / name).read_text(encoding='utf-8-sig')

    def test_capability_lookup_does_not_import_pricing_storage(self):
        self.assertNotIn('crate::model_contract_storage', self.source('resource_model.rs'))

    def test_resource_admission_does_not_import_the_legacy_http_gateway(self):
        for name in ['resource_binding.rs', 'resource_probe.rs']:
            with self.subTest(source=name):
                self.assertNotIn('crate::native_gateway::', self.source(name))


if __name__ == '__main__':
    unittest.main()
