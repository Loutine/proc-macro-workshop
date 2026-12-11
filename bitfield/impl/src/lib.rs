use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote, quote_spanned};
use syn::{parse_macro_input, spanned::Spanned, Field, Fields, ItemEnum, ItemStruct};
#[proc_macro_attribute]
pub fn bitfield(_args: TokenStream, input: TokenStream) -> TokenStream {
    let item = parse_macro_input!(input as ItemStruct);
    impl_bitfield(&item)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn impl_bitfield(input: &ItemStruct) -> syn::Result<TokenStream2> {
    let name = &input.ident;
    let fields = &input.fields;

    let bitchecks: Vec<_> = fields
        .iter()
        .map(|f| impl_bitcheck(f))
        .collect::<syn::Result<Vec<TokenStream2>>>()?;
    let tys: Vec<_> = input.fields.iter().map(|f| &f.ty).collect();
    let total_bit = quote! {#(<#tys as ::bitfield::Specifier>::BITS)+*};
    let check = impl_check(total_bit);
    let size = quote! {(#(<#tys as ::bitfield::Specifier>::BITS)+*).div_ceil(8)};
    let methods = impl_setter_and_getter(&input.fields)?;
    Ok(quote! {
        #[repr(C)]
        pub struct #name {
            data: [u8; #size],
        }
        impl #name {
            pub fn new() -> Self {
                Self {
                    data: [0; #size],
                }
            }
            #methods
        }
        #check
        #(#bitchecks)*
    })
}

fn impl_check(total_bit: TokenStream2) -> TokenStream2 {
    let check = quote! {
        const _:() ={
        fn check() {
            let _: <<::bitfield::checks::Mod8<{ (#total_bit) % 8 }>
                    as ::bitfield::checks::Mod8Kind>::Output
                as ::bitfield::checks::TotalSizeIsMultipleOfEightBits
            >::Check;
        };
        };
    };
    check
}
fn impl_setter_and_getter(fields: &Fields) -> syn::Result<TokenStream2> {
    let mut offset = quote! {0usize};
    let mut methods = TokenStream2::new();
    for field in fields {
        let Some(name) = &field.ident else {
            return Err(syn::Error::new(field.span(), "no field name"));
        };
        let ty = &field.ty;
        let getter_ident = format_ident!("get_{}", name);
        let setter_ident = format_ident!("set_{}", name);
        let method = quote! {
            pub fn #getter_ident(&self) -> <#ty as ::bitfield::Specifier>::Output {
                let offset = #offset;
                let mut val: u64 = 0;
                let width = <#ty as ::bitfield::Specifier>::BITS;
                for i in 0..width {
                    let pos = offset + i;
                    val |= (((self.data[pos / 8] >> (pos % 8)) & 1) as u64) << i;
                }
                <#ty as ::bitfield::Specifier>::from_u64(val)
            }
            pub fn #setter_ident(&mut self, input: <#ty as ::bitfield::Specifier>::Output) -> &mut Self {
                let offset = #offset;
                let width = <#ty as ::bitfield::Specifier>::BITS;
                let input = <#ty as ::bitfield::Specifier>::into_u64(input);
                for i in 0..width {
                    let pos = offset + i;
                    let byte_idx = pos / 8;
                    let bit_idx = pos % 8;
                    let bit = ((input >> i) & 1) as u8;
                    self.data[byte_idx] =
                        self.data[byte_idx] &
                        !(1 << bit_idx) | ((bit == 1) as u8) << bit_idx;
                }
                self
            }
        };
        offset.extend(quote! {+ <#ty as ::bitfield::Specifier>::BITS});
        methods.extend(method);
    }
    Ok(methods)
}
#[proc_macro]
pub fn bitsbuilder(input: TokenStream) -> TokenStream {
    let end = parse_macro_input!(input as syn::LitInt);

    impl_bits(end)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn impl_bits(end: syn::LitInt) -> syn::Result<TokenStream2> {
    let end: usize = end.base10_parse()?;

    let mut result: TokenStream2 = (1..=end)
        .map(|x| {
            let id = format_ident!("B{}", x.to_string());
            let output = match x {
                0..=8 => format_ident!("u8"),
                9..=16 => format_ident!("u16"),
                17..=32 => format_ident!("u32"),
                33..=64 => format_ident!("u64"),
                65..=128 => format_ident!("u128"),
                _ => format_ident!("usize"),
            };
            quote! {
                pub enum #id {}
                impl ::bitfield::Specifier for #id {
                    const BITS: usize = #x;
                    type Output = #output;
                    fn from_u64(val: u64) -> Self::Output {
                        val as #output
                    }

                    fn into_u64(val: Self::Output) -> u64 {
                        val as u64
                    }
                }
            }
        })
        .collect();
    let impl_bool = quote! {
        impl ::bitfield::Specifier for bool {
            const BITS: usize = 1;
            type Output = bool;
            fn from_u64(val: u64) -> Self::Output {
                val != 0
            }
            fn into_u64(val: Self::Output) -> u64 {
                val as u64
            }
        }
    };

    result.extend(impl_bool);
    return Ok(result);
}

#[proc_macro_derive(BitfieldSpecifier)]
pub fn bitfield_specifier(input: TokenStream) -> TokenStream {
    let ast = parse_macro_input!(input as ItemEnum);

    impl_bitfield_specifier(&ast)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn impl_bitfield_specifier(input: &ItemEnum) -> syn::Result<TokenStream2> {
    let size = input.variants.len();
    if !size.is_power_of_two() {
        return Err(syn::Error::new(
            proc_macro2::Span::call_site(),
            "BitfieldSpecifier expected a number of variants which is a power of 2",
        ));
    }
    let bits = size.trailing_zeros() as usize;
    let name = &input.ident;
    let idents: Vec<_> = input.variants.iter().map(|v| &v.ident).collect();

    let range_checks: Vec<_> = input
        .variants
        .iter()
        .map(|v| {
            let ident = &v.ident;
            quote_spanned! {
            ident.span()=>
                    const _: () = {
                        fn check() {
                            let _: <
                                <::bitfield::checks::RangeCheck<{(#name::#ident as usize) < (1usize << #bits)}>
                                as ::bitfield::checks::RangeCheckKind>::Result
                                as ::bitfield::checks::DiscriminantInRange
                                >::Check;
                        }
                    };
            }
        })
        .collect();
    Ok(quote! {
        impl ::bitfield::Specifier for #name {
            const BITS: usize = #bits;
            type Output = Self;
            fn from_u64(raw: u64) -> Self::Output {
                match raw {
                    #( x if x == #name::#idents as u64 => { return #name::#idents; }, )*
                    _ => unreachable!()
                }
            }
            fn into_u64(val: Self::Output) -> u64 {
                val as u64
            }
        }
        #(#range_checks)*
    })
}

fn impl_bitcheck(field: &Field) -> syn::Result<TokenStream2> {
    let ty = &field.ty;
    let attrs = &field.attrs;
    if let Some(attr) = attrs.iter().find(|a| a.path().is_ident("bits")) {
        let nv = attr.meta.require_name_value()?;
        let expr = &nv.value;
        let result: TokenStream2 = quote_spanned! {
            nv.value.span() =>
                const _ : [(); #expr] = [(); <#ty as ::bitfield::Specifier>::BITS ];
        };

        Ok(result)
    } else {
        Ok(TokenStream2::new())
    }
}
