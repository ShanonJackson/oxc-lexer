//! What `ContentEq` does not look at although others rely on it: tools write into the fields that a parser leaves empty, and they push to vectors.
use oxc_allocator::{Address, GetAddress, Vec as AVec};
use oxc_ast::AstKind;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use std::collections::HashSet;

/// Where the nodes are, and where vectors claim to have room for more elements.
#[derive(Default)]
struct Rooms {
    nodes: HashSet<Address>,
    free: Vec<Address>,
}
macro_rules! rooms {
    ($($visit:ident $walk:ident $element:ty,)*) => {
        impl<'a> Visit<'a> for Rooms {
            fn enter_node(&mut self, kind: AstKind<'a>) {
                self.nodes.insert(kind.address());
            }
            $(fn $visit(&mut self, it: &AVec<'a, $element>) {
                let bytes = it.len() * size_of::<$element>()..it.capacity() * size_of::<$element>();
                // SAFETY: a vector with room has an address.
                self.free.extend(bytes.step_by(8).map(|i| unsafe { Address::from_ptr(it.as_ptr().cast::<u8>().wrapping_add(i)) }));
                walk::$walk(self, it);
            })*
        }
    };
}
rooms! {
    visit_directives walk_directives Directive<'a>,
    visit_statements walk_statements Statement<'a>,
    visit_array_expression_elements walk_array_expression_elements ArrayExpressionElement<'a>,
    visit_object_property_kinds walk_object_property_kinds ObjectPropertyKind<'a>,
    visit_template_elements walk_template_elements TemplateElement<'a>,
    visit_expressions walk_expressions Expression<'a>,
    visit_arguments walk_arguments Argument<'a>,
    visit_array_assignment_target_elements walk_array_assignment_target_elements ArrayAssignmentTargetElement<'a>,
    visit_assignment_target_properties walk_assignment_target_properties AssignmentTargetProperty<'a>,
    visit_variable_declarators walk_variable_declarators VariableDeclarator<'a>,
    visit_switch_cases walk_switch_cases SwitchCase<'a>,
    visit_binding_properties walk_binding_properties BindingProperty<'a>,
    visit_array_pattern_elements walk_array_pattern_elements ArrayPatternElement<'a>,
    visit_formal_parameter_list walk_formal_parameter_list FormalParameter<'a>,
    visit_decorators walk_decorators Decorator<'a>,
    visit_class_elements walk_class_elements ClassElement<'a>,
    visit_import_declaration_specifiers walk_import_declaration_specifiers ImportDeclarationSpecifier<'a>,
    visit_import_attributes walk_import_attributes ImportAttribute<'a>,
    visit_export_specifiers walk_export_specifiers ExportSpecifier<'a>,
    visit_jsx_children walk_jsx_children JSXChild<'a>,
    visit_jsx_attribute_items walk_jsx_attribute_items JSXAttributeItem<'a>,
    visit_ts_class_implements_list walk_ts_class_implements_list TSClassImplements<'a>,
    visit_ts_enum_members walk_ts_enum_members TSEnumMember<'a>,
    visit_ts_types walk_ts_types TSType<'a>,
    visit_ts_tuple_elements walk_ts_tuple_elements TSTupleElement<'a>,
    visit_ts_type_parameters walk_ts_type_parameters TSTypeParameter<'a>,
    visit_ts_interface_heritages walk_ts_interface_heritages TSInterfaceHeritage<'a>,
    visit_ts_signatures walk_ts_signatures TSSignature<'a>,
}

/// What is wrong with a tree that is equal otherwise, in words.
pub fn hidden(mine: &Program, want: &Program) -> Option<String> {
    let mut rooms = Rooms::default();
    rooms.visit_program(mine);
    if rooms.free.iter().any(|place| rooms.nodes.contains(place)) {
        return Some("a vector claims room for more elements where there is a node".into());
    }
    // Every field of every node. Most of what this prints is spans, so that it takes too long for large files.
    if want.source_text.len() > 2000 {
        return None;
    }
    let mine = format!("{mine:?}");
    if mine.contains("Cell { value: Some(") {
        return Some("a scope, symbol, reference or label has a number already".into());
    }
    // A semantic analysis may have filled the cells of the other tree meanwhile, and the numbers of the nodes are others.
    let print = |s: &str| -> String {
        s.split("Cell { value: ").enumerate().map(|(i, s)| if i == 0 { s } else { s.split_once(" }").map_or(s, |s| s.1) }).collect()
    };
    let (a, b) = (print(&mine), print(&format!("{want:?}")));
    let i = a.bytes().zip(b.bytes()).position(|(a, b)| a != b)?;
    let near = |s: &str| String::from_utf8_lossy(&s.as_bytes()[i.saturating_sub(60)..s.len().min(i + 60)]).into_owned();
    Some(format!("a field differs: {}\n      oxc_parser: {}", near(&a), near(&b)))
}
