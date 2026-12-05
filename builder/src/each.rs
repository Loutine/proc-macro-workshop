use syn::{
    parse::{Parse, ParseStream},
    Field, LitStr, Token,
};

mod kw {
    syn::custom_keyword!(each);
}

pub struct Each {
    each: kw::each,
    eq: Token![=],
    pub arg: LitStr,
}

impl Parse for Each {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        Ok(Each {
            each: input.parse()?,
            eq: input.parse()?,
            arg: input.parse()?,
        })
    }
}
