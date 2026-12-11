use syn::{
    parse::{Parse, ParseStream},
    LitStr, Token,
};

mod kw {
    syn::custom_keyword!(each);
}

pub struct Each {
    _each: kw::each,
    _eq: Token![=],
    pub arg: LitStr,
}

impl Parse for Each {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        Ok(Each {
            _each: input.parse()?,
            _eq: input.parse()?,
            arg: input.parse()?,
        })
    }
}
