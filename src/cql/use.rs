use super::query::TypeError;

/// La representación e implementación del comando Use de SQL
#[derive(Debug, PartialEq, Clone)]
pub struct Use {
    pub ks_name: String,
}

impl Use {
    pub fn new(query: &str) -> Result<Self, TypeError> {
        let mut data: Vec<&str> = query.split(' ').collect::<Vec<&str>>();
        if data.len() != 2 {
            return Err(TypeError::InvalidSyntax);
        }
        if data[1].to_string().ends_with(';') {
            data[1] = &data[1][..data[1].len() - 1];
        }
        Ok(Self {
            ks_name: data[1].to_string(),
        })
    }
}
