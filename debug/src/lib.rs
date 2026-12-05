use std::collections::HashSet;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{
    parse::Parse, parse_macro_input, parse_quote, visit::Visit, Data::Struct, DataStruct,
    DeriveInput, Error, Expr, ExprLit, Field, Fields, GenericArgument, GenericParam, Generics,
    Ident, LitStr, Path, PathArguments::AngleBracketed, Token, Type, WherePredicate,
};

#[proc_macro_derive(CustomDebug, attributes(debug))]
pub fn derive(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let ast = parse_macro_input!(input as DeriveInput);

    let tk = impl_debug_trait(&ast)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into();
    tk
}

fn impl_debug_trait(ast: &DeriveInput) -> syn::Result<TokenStream> {
    let name = &ast.ident;
    let Struct(DataStruct { fields, .. }) = &ast.data else {
        return Err(Error::new_spanned(name, "not a struct"));
    };

    let mut debug_bounds: Vec<DebugBounds> = Vec::new();
    if let Some(attr) = &ast
        .attrs
        .iter()
        .find(|a| a.path().is_ident(&format_ident!("debug")))
    {
        debug_bounds.push(attr.parse_args::<DebugBounds>()?);
    }

    let attr_segments = debug_bounds
        .iter()
        .map(|x| x.clause())
        .collect::<syn::Result<Vec<WherePredicate>>>()?;
    let generics = impl_generics_clauses(&fields, &ast.generics, attr_segments);
    let (impl_generics, ty_generics, where_clauses) = generics.split_for_impl();
    let segments = fields
        .iter()
        .map(impl_struct_segment)
        .collect::<syn::Result<Vec<_>>>()?;
    Ok(quote!(
        impl #impl_generics ::std::fmt::Debug for #name #ty_generics #where_clauses {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.debug_struct(stringify!(#name))
                    #(#segments)*
                .finish()
            }
        }
    ))
}

fn impl_struct_segment(field: &Field) -> syn::Result<TokenStream> {
    let name = &field.ident;
    let debug_attr = field.attrs.iter().find(|a| a.meta.path().is_ident("debug"));
    if let Some(attr) = debug_attr {
        let nv = attr.meta.require_name_value()?;
        return match &nv.value {
            Expr::Lit(ExprLit {
                lit: syn::Lit::Str(s),
                ..
            }) => {
                let fmt_str = s.value();
                Ok(quote! {
                    .field_with(stringify!(#name), |fmt| ::std::write!(fmt, #fmt_str,&self.#name))
                })
            }
            other => Err(syn::Error::new_spanned(other, "expected a string literal")),
        };
    } else {
        Ok(quote! {
            .field(stringify!(#name), &self.#name)
        })
    }
}

fn impl_generics_clauses(
    fields: &Fields,
    generics: &Generics,
    attr_predicates: Vec<WherePredicate>,
) -> Generics {
    let mut generics = generics.clone();
    let mut path_visitor = PathVisitor::new(&generics);
    path_visitor.traverse_fields(fields);
    let tys: Vec<WherePredicate> = path_visitor
        .needed
        .iter()
        .map(|t| parse_quote!(#t: ::std::fmt::Debug))
        .collect();
    let clauses = generics.make_where_clause();
    if attr_predicates.is_empty() {
        clauses.predicates.extend(tys);
    } else {
        clauses.predicates.extend(attr_predicates);
    }
    return generics;
}

struct PathVisitor {
    hatch: Vec<String>,
    params: HashSet<Ident>,
    needed: HashSet<Path>,
}
impl PathVisitor {
    fn new(generics: &Generics) -> Self {
        let mut result = Self {
            hatch: vec!["PhantomData".into()],
            params: HashSet::new(),
            needed: HashSet::new(),
        };

        for param in &generics.params {
            if let GenericParam::Type(t) = param {
                result.params.insert(t.ident.clone());
            }
        }

        result
    }

    fn traverse_fields(&mut self, f: &Fields) {
        for field in f {
            self.visit_type(&field.ty);
        }
    }
}
impl<'ast> syn::visit::Visit<'ast> for PathVisitor {
    fn visit_path(&mut self, i: &'ast syn::Path) {
        if self.params.contains(&i.segments[0].ident) {
            self.needed.insert(i.clone());
        }

        if let Some(seg) = i.segments.last() {
            if self.hatch.contains(&seg.ident.to_string()) {
                return;
            } else {
                if let AngleBracketed(args) = &seg.arguments {
                    for arg in &args.args {
                        if let GenericArgument::Type(Type::Path(p)) = arg {
                            self.visit_path(&p.path);
                        }
                    }
                }
            }
        }
    }
}

mod kw {
    use syn::custom_keyword;
    custom_keyword!(bound);
}

#[allow(dead_code)]
struct DebugBounds {
    bound: kw::bound,
    eq: Token![=],
    clause: LitStr,
}

impl Parse for DebugBounds {
    fn parse(input: syn::parse::ParseStream) -> syn::Result<Self> {
        Ok(Self {
            bound: input.parse()?,
            eq: input.parse()?,
            clause: input.parse()?,
        })
    }
}
impl DebugBounds {
    fn clause(&self) -> syn::Result<WherePredicate> {
        self.clause.parse::<WherePredicate>()
    }
}
