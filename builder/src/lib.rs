mod each;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{
    self, parse_macro_input, Data, DataStruct, Error, Field, Fields, GenericArgument, Ident, Path,
    PathArguments, Type, TypePath,
};

#[proc_macro_derive(Builder, attributes(builder))]
pub fn derive(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let ast = parse_macro_input!(input);
    derive_builder(&ast)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn derive_builder(ast: &syn::DeriveInput) -> syn::Result<TokenStream> {
    let name = &ast.ident;
    let Data::Struct(DataStruct { fields, .. }) = &ast.data else {
        return Err(Error::new_spanned(&ast.ident, "not a struct"));
    };
    let impl_struct = make_impl_struct(fields, name);
    let impl_builder = make_impl_builder(fields, name)?;

    let struct_builder = make_struct_builder(fields, name);
    let generated = quote! {#struct_builder #impl_builder #impl_struct};
    Ok(generated)
}

fn get_argumented_type(ty: &Type) -> Option<&Type> {
    let Type::Path(TypePath {
        qself: None, path, ..
    }) = ty
    else {
        return None;
    };

    if path.segments.len() != 1 {
        return None;
    }
    let seg = path.segments.last()?;
    let PathArguments::AngleBracketed(args) = &seg.arguments else {
        return None;
    };

    args.args.last().and_then(|x| {
        if let GenericArgument::Type(t) = x {
            Some(t)
        } else {
            None
        }
    })
}

fn is_type_field(f: &Field, ty: &str) -> bool {
    if let Type::Path(TypePath {
        path: Path { segments: s, .. },
        ..
    }) = &f.ty
    {
        s.iter().last().is_some_and(|x| x.ident == ty)
    } else {
        false
    }
}

fn make_impl_struct(fs: &Fields, name: &Ident) -> TokenStream {
    let builder_name = format_ident!("{}Builder", name);
    let segments: TokenStream = fs
        .iter()
        .map(|f| {
            let name = &f.ident;
            if !is_attributed(f) {
                quote! {#name: ::std::option::Option::None,}
            } else {
                quote! {#name: ::std::option::Option::Some(::std::vec::Vec::new()),}
            }
        })
        .collect();
    quote! {
        impl #name {
                pub fn builder() -> #builder_name {
                    #builder_name {
                        #segments
                    }
                }
            }
    }
}

fn make_struct_builder(fs: &Fields, name: &Ident) -> TokenStream {
    let segments: Vec<_> = fs
        .iter()
        .map(|f| {
            let ident = &f.ident;
            let ty = &f.ty;
            if is_type_field(f, "Option") {
                quote! {#ident: #ty}
            } else {
                quote! {#ident: ::std::option::Option<#ty>}
            }
        })
        .collect();
    let builder_name = format_ident!("{}Builder", name);

    quote! {
        pub struct #builder_name {
            #(#segments,)*
        }
    }
}

fn make_impl_builder(fs: &Fields, name: &Ident) -> syn::Result<TokenStream> {
    let builder_name = format_ident!("{}Builder", name);
    let setter_segments: TokenStream = fs.iter().map(make_setter).collect::<syn::Result<_>>()?;

    let build_assign_segments: Vec<TokenStream> = fs
        .iter()
        .map(|f| {
            let f_name = &f.ident;
            if is_type_field(f, "Option") {
                quote! {#f_name: self.#f_name.take()}
            } else {
                quote! {#f_name: self.#f_name.take().unwrap()}
            }
        })
        .collect();

    let fs_name: Vec<_> = fs
        .iter()
        .filter(|x| !is_type_field(x, "Option"))
        .map(|f| &f.ident)
        .collect();
    Ok(quote! {
        impl #builder_name {
            #setter_segments

            fn build(&mut self) -> ::std::result::Result<#name, ::std::boxed::Box<dyn ::std::error::Error>> {
                #(
                    if self.#fs_name.is_none() {
                        let msg = format!("this field is not built yet: {}", stringify!(#fs_name));
                        return ::std::result::Result::Err(msg.into());
                    }
                )*

                ::std::result::Result::Ok(
                    #name {
                        #(#build_assign_segments,)*
                    }
                )
            }
        }
    })
}
fn is_attributed(f: &Field) -> bool {
    f.attrs
        .iter()
        .find(|attr| attr.path().is_ident("builder"))
        .is_some()
}
fn make_setter(f: &Field) -> syn::Result<TokenStream> {
    let name = &f.ident;
    let attributed = f.attrs.iter().find(|attr| attr.path().is_ident("builder"));

    if let Some(attr) = attributed {
        let each: each::Each = attr
            .parse_args::<each::Each>()
            .map_err(|_| Error::new_spanned(&attr.meta, "expected `builder(each = \"...\")`"))?;
        let ident_arg = format_ident!("{}", each.arg.value());
        if !is_type_field(f, "Vec") {
            return Err(syn::Error::new_spanned(&f.ty, "should be Vec"));
        } else {
            let inner = get_argumented_type(&f.ty);
            Ok(quote! {
                pub fn #ident_arg (&mut self, item: #inner) -> &mut Self {
                    self.#name.get_or_insert_with(|| ::std::vec::Vec::new()).push(item);
                    self
                }
            })
        }
    } else {
        let ty;
        if is_type_field(f, "Option") {
            ty = get_argumented_type(&f.ty).unwrap();
        } else {
            ty = &f.ty;
        }
        Ok(quote! {
            pub fn #name (&mut self, #name: #ty) -> &mut Self {
                self.#name = ::std::option::Option::Some(#name);
                self
            }
        })
    }
}
