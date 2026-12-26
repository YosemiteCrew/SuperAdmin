use serde_json::{from_value, json, to_value};
use superadmin_types::{
    AdminRole, AdminUser, Organization, OrganizationPlan, OrganizationStatus, PaginationParams,
};

#[test]
fn admin_role_and_timestamps_round_trip() {
    for (name, role) in [
        ("superadmin", AdminRole::Superadmin),
        ("admin", AdminRole::Admin),
        ("viewer", AdminRole::Viewer),
    ] {
        let wire = json!({
            "id": "test-1", "email": "sample@example.invalid", "role": name,
            "createdAt": "2022-10-10T00:00:00Z", "updatedAt": "2024-06-11T12:15:30Z",
        });
        let admin: AdminUser = from_value(wire.clone()).unwrap();
        assert_eq!(admin.role, role);
        assert_eq!(admin.created_at, "2022-10-10T00:00:00Z");
        assert_eq!(admin.updated_at, "2024-06-11T12:15:30Z");
        assert_eq!(to_value(admin).unwrap(), wire);
        let mut missing = wire;
        missing.as_object_mut().unwrap().remove("role");
        assert!(from_value::<AdminUser>(missing).is_err());
    }
    assert!(from_value::<AdminRole>(json!("SuperAdmin")).is_err());
}

#[test]
fn organization_plan_and_status_are_independent() {
    for (tier, plan) in [
        ("free", OrganizationPlan::Free),
        ("pro", OrganizationPlan::Pro),
        ("enterprise", OrganizationPlan::Enterprise),
    ] {
        for (state, status) in [
            ("active", OrganizationStatus::Active),
            ("suspended", OrganizationStatus::Suspended),
            ("deleted", OrganizationStatus::Deleted),
        ] {
            let wire = json!({
                "id": "test-2", "name": "Clinic Δ", "createdAt": "2024-02-29",
                "plan": tier, "status": state,
            });
            let org: Organization = from_value(wire.clone()).unwrap();
            assert_eq!(org.plan, plan);
            assert_eq!(org.status, status);
            assert_eq!(org.name, "Clinic Δ");
            assert_eq!(to_value(org).unwrap(), wire);
        }
    }
    assert!(from_value::<OrganizationPlan>(json!("basic")).is_err());
    assert!(from_value::<OrganizationStatus>(json!("inactive")).is_err());
}

#[test]
fn pagination_preserves_numbers_without_coercing_inputs() {
    for wire in [
        json!({"page": 1, "pageSize": 25}),
        json!({"page": -0.5, "pageSize": 0}),
        json!({"page": 2.25, "pageSize": 12.5}),
    ] {
        let params: PaginationParams = from_value(wire.clone()).unwrap();
        assert_eq!(Some(params.page), wire["page"].as_f64());
        assert_eq!(Some(params.page_size), wire["pageSize"].as_f64());
        let serialized = to_value(params).unwrap();
        assert_eq!(serialized["page"].as_f64(), wire["page"].as_f64());
        assert_eq!(serialized["pageSize"].as_f64(), wire["pageSize"].as_f64());
    }
    for bad in [
        json!({"page": "1", "pageSize": 25}),
        json!({"page": 1, "page_size": 5}),
        json!({"page": 1, "pageSize": null}),
    ] {
        assert!(from_value::<PaginationParams>(bad).is_err());
    }
}
