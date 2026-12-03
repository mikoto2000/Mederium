ALTER TABLE resource_dispatch_claims ADD COLUMN world_usage_before INTEGER CHECK(world_usage_before>=0);
ALTER TABLE resource_dispatch_claims ADD COLUMN world_cap_before INTEGER CHECK(world_cap_before>0);
