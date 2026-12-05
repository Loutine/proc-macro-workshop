use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::quote;
use syn::{parse_macro_input, spanned::Spanned, visit_mut::VisitMut, Item, ItemFn, Pat};

#[proc_macro_attribute]
pub fn sorted(_args: TokenStream, input: TokenStream) -> TokenStream {
    let item = parse_macro_input!(input as Item);
    let span = Span::call_site();
    process_item(&item, span)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn process_item(item: &Item, span: Span) -> syn::Result<TokenStream2> {
    match item {
        Item::Enum(e) => {
            let variants: Vec<_> = e.variants.iter().collect();
            let mut i: usize;
            for (idx, v) in variants.iter().enumerate() {
                i = idx + 1;
                while i < variants.len() {
                    let v2 = variants[i];
                    if v.ident > v2.ident {
                        return Err(syn::Error::new(
                            v2.ident.span(),
                            format!("{} should sort before {}", v2.ident, v.ident),
                        ));
                    }
                    i += 1;
                }
            }
            return Ok(quote!(#item));
        }
        _ => {
            return Err(syn::Error::new(span, "expected enum or match expression"));
        }
    }
}

#[proc_macro_attribute]
pub fn check(_args: TokenStream, input: TokenStream) -> TokenStream {
    let mut item = parse_macro_input!(input as ItemFn);
    let mut visitor = FnVisitor::new();
    visitor.visit_item_fn_mut(&mut item);

    if let Some(err) = visitor.error {
        let error = syn::Error::into_compile_error(err);
        return quote!(#item #error).into();
    }
    quote!(#item).into()
}

struct FnVisitor {
    error: Option<syn::Error>,
}
impl FnVisitor {
    fn new() -> Self {
        Self { error: None }
    }
}
impl VisitMut for FnVisitor {
    fn visit_expr_match_mut(&mut self, i: &mut syn::ExprMatch) {
        if i.attrs
            .extract_if(.., |x| x.path().is_ident("sorted"))
            .next()
            .is_none()
        {
            return;
        }
        let arms = &i.arms;
        let mut idx2;
        for (idx1, arm1) in arms.iter().enumerate() {
            idx2 = idx1 + 1;
            while idx2 < arms.len() {
                let arm2 = &arms[idx2];
                let arm_str1 = get_pattern_string(&arm1.pat);
                let arm_str2 = get_pattern_string(&arm2.pat);

                if let (Some((str1, span1)), Some((str2, span2))) = (&arm_str1, &arm_str2) {
                    if str1 == "_" {
                        self.error = Some(syn::Error::new(
                            span1.clone(),
                            "wild pattern should be the last arm.",
                        ));
                        return;
                    }
                    if str2 == "_" && idx2 != arms.len() - 1 {
                        self.error = Some(syn::Error::new(
                            span2.clone(),
                            "wild pattern should be the last arm.",
                        ));
                        return;
                    }

                    if str1 > str2 {
                        self.error = Some(syn::Error::new(
                            span2.clone(),
                            format!("{} should sort before {}", str2, str1),
                        ));
                        return;
                    }
                } else if arm_str1.is_none() {
                    self.error = Some(syn::Error::new_spanned(
                        &arm1.pat,
                        "unsupported by #[sorted]",
                    ));
                    return;
                } else {
                    self.error = Some(syn::Error::new_spanned(
                        &arm2.pat,
                        "unsupported by #[sorted]",
                    ));
                    return;
                }
                idx2 += 1;
            }
        }
    }
}
fn get_pattern_string(p: &Pat) -> Option<(String, Span)> {
    match p {
        Pat::Path(expr_path) => Some((path_string(&expr_path.path), expr_path.path.span())),
        Pat::TupleStruct(pat_tuple_struct) => Some((
            path_string(&pat_tuple_struct.path),
            pat_tuple_struct.path.span(),
        )),
        Pat::Wild(w) => Some(("_".to_string(), w.span())),
        Pat::Ident(id) => Some((id.ident.to_string(), id.ident.span())),
        _ => None,
    }
}
fn path_string(path: &syn::Path) -> String {
    path.segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect::<Vec<_>>()
        .join("::")
}
