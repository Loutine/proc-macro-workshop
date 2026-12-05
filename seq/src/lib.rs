use std::ops::Range;

use proc_macro::TokenStream;
use proc_macro2::Delimiter;
use proc_macro2::TokenStream as TokenStream2;
use proc_macro2::TokenTree;
use quote::quote;
use syn::{braced, parse::Parse, parse_macro_input, Token};

#[proc_macro]
pub fn seq(input: TokenStream) -> TokenStream {
    let seq_exp = parse_macro_input!(input as SeqExp);
    seq_exp
        .make_repetition()
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[allow(dead_code)]
struct SeqExp {
    var: syn::Ident,
    beg: syn::LitInt,
    end: syn::LitInt,
    inclusive: bool,
    content: TokenStream2,
}

impl Parse for SeqExp {
    fn parse(input: syn::parse::ParseStream) -> syn::Result<Self> {
        let var = input.parse()?;
        input.parse::<Token![in]>()?;
        let beg = input.parse()?;
        input.parse::<Token![..]>()?;
        let inclusive = input.parse::<Token![=]>().is_ok();
        let end = input.parse()?;
        let content;
        braced!(content in input);
        let content: TokenStream2 = content.parse()?;

        Ok(Self {
            var,
            beg,
            inclusive,
            end,
            content,
        })
    }
}

impl SeqExp {
    fn make_repetition(&self) -> syn::Result<TokenStream2> {
        let beg = self.beg.base10_parse::<u16>()?;
        let mut end = self.end.base10_parse::<u16>()?;
        if self.inclusive {
            end += 1;
        }

        let (found, tok) = expand_section(&self.var, &(beg..end), self.content.clone());
        if found {
            return Ok(tok);
        }
        let rep: Vec<TokenStream2> = (beg..end)
            .into_iter()
            .map(|n| self.make_substitution(n))
            .collect();
        Ok(quote! {
            #(#rep)*
        })
    }

    fn make_substitution(&self, n: u16) -> TokenStream2 {
        let content = self.content.clone();
        substitution(&self.var, n, content)
    }
}

fn expand_section(id: &syn::Ident, r: &Range<u16>, content: TokenStream2) -> (bool, TokenStream2) {
    let mut found = false;
    let mut result = TokenStream2::new();
    let items: Vec<TokenTree> = content.into_iter().collect();
    let mut index = 0;

    while index < items.len() {
        if let (Some(TokenTree::Punct(p1)), Some(TokenTree::Group(g)), Some(TokenTree::Punct(p2))) =
            (items.get(index), items.get(index + 1), items.get(index + 2))
        {
            if p1.as_char() == '#' && p2.as_char() == '*' && g.delimiter() == Delimiter::Parenthesis
            {
                found = true;
                let rep: Vec<TokenStream2> =
                    r.clone().map(|n| substitution(id, n, g.stream())).collect();
                result.extend(rep);
                index += 3;
            } else {
                result.extend([items[index].clone()]);
                index += 1;
            }
        } else if let TokenTree::Group(g) = &items[index] {
            let (f, tok) = expand_section(id, r, g.stream());
            found |= f;

            let mut new = proc_macro2::Group::new(g.delimiter(), tok);
            new.set_span(g.span());
            result.extend([TokenTree::Group(new)]);
            index += 1;
        } else {
            result.extend([items[index].clone()]);
            index += 1;
        }
    }
    (found, result)
}
fn substitution(id: &syn::Ident, to: u16, content: TokenStream2) -> TokenStream2 {
    let mut result = TokenStream2::new();
    let items: Vec<TokenTree> = content.into_iter().collect();
    let mut index = 0;
    while index < items.len() {
        match &items[index] {
            TokenTree::Group(group) => {
                let seg = substitution(id, to, group.stream());
                let mut new = TokenTree::Group(proc_macro2::Group::new(group.delimiter(), seg));
                new.set_span(group.span());
                result.extend([new]);
                index += 1;
            }
            TokenTree::Ident(i) => {
                if *i == *id {
                    let new = TokenTree::Literal(proc_macro2::Literal::u16_unsuffixed(to));
                    result.extend([new]);
                    index += 1;
                } else if matches!(
                    items.get(index + 1),
                    Some(TokenTree::Punct(p)) if p.as_char() == '~'
                ) && matches!(items.get(index + 2), Some(TokenTree::Ident(next)) if next == id)
                {
                    let new_id = format!("{}{}", i, to);
                    let new = TokenTree::Ident(proc_macro2::Ident::new(&new_id, i.span()));
                    result.extend([new]);
                    index += 3;
                } else {
                    let new = TokenTree::Ident(i.clone());
                    result.extend([new]);
                    index += 1;
                }
            }
            _ => {
                result.extend([items[index].clone()]);
                index += 1;
            }
        }
    }
    result
}
