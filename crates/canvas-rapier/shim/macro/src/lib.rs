use proc_macro::TokenStream;
use syn::visit_mut::VisitMut;

struct Strip;

fn keep(attr: &syn::Attribute) -> bool {
  !attr.path().is_ident("wasm_bindgen")
}

impl VisitMut for Strip {
  fn visit_field_mut(&mut self, field: &mut syn::Field) {
    field.attrs.retain(keep);
    syn::visit_mut::visit_field_mut(self, field);
  }

  fn visit_impl_item_fn_mut(&mut self, item: &mut syn::ImplItemFn) {
    item.attrs.retain(keep);
    syn::visit_mut::visit_impl_item_fn_mut(self, item);
  }
}

#[proc_macro_attribute]
pub fn wasm_bindgen(_attr: TokenStream, item: TokenStream) -> TokenStream {
  let mut item = match syn::parse::<syn::Item>(item.clone()) {
    Ok(item) => item,
    Err(_) => return item,
  };
  // JS imports (console.log) have no native counterpart.
  if let syn::Item::ForeignMod(_) = item {
    return TokenStream::new();
  }
  Strip.visit_item_mut(&mut item);
  quote::quote!(#item).into()
}
