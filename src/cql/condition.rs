use std::collections::HashMap;

use crate::cql::query::TypeError;

///
/// La representación e implementación de las expresiones de busqueda
///
#[derive(Debug, PartialEq, Clone)]
pub enum Operador {
    Mayor,
    MayorOIgual,
    Menor,
    MenorOIgual,
    Igual,
    Error,
}

///
/// Condicion compuesta por un operador y los valores
/// a los que se le aplicara dicho operador
///
#[derive(Debug, PartialEq, Clone)]
pub struct Condition {
    pub operador: Operador,
    pub valores: (String, String),
}

///
/// Abstraccion de expresiones compuesta por condiciones
///
#[derive(Debug, PartialEq, Clone)]
pub enum Expresion {
    Condition(Condition),
    Not(Box<Expresion>),
    And(Box<Expresion>, Box<Expresion>),
    Or(Box<Expresion>, Box<Expresion>),
    All,
}

///
/// Identifica el operador y los operandos
///
fn split_condition(str: &str) -> (Operador, Vec<&str>) {
    if str.contains(">=") {
        return (
            Operador::MayorOIgual,
            str.split(">=").collect::<Vec<&str>>(),
        );
    } else if str.contains("<=") {
        return (
            Operador::MenorOIgual,
            str.split("<=").collect::<Vec<&str>>(),
        );
    } else if str.contains('<') {
        return (Operador::Menor, str.split('<').collect::<Vec<&str>>());
    } else if str.contains('>') {
        return (Operador::Mayor, str.split('>').collect::<Vec<&str>>());
    } else if str.contains('=') {
        return (Operador::Igual, str.split('=').collect::<Vec<&str>>());
    }
    (Operador::Error, Vec::<&str>::new())
}

///
/// Crea la Condition de busqueda
/// Si no se puede crear devuelve InvalidSintax.
///
fn make_condition(str: &str, pk: &mut HashMap<String, String>) -> Result<Condition, TypeError> {
    let (op, strvec) = split_condition(str);

    if strvec.len() != 2 {
        return Err(TypeError::InvalidSyntax);
    }

    let col = strvec[0].replace(['\'', '"'], "").trim().to_string();
    let val = strvec[1].replace(['\'', '"'], "").trim().to_string();

    if !pk.contains_key(&col) {
        pk.insert(col.to_string(), val.to_string());
    }

    match op {
        Operador::Error => Err(TypeError::InvalidSyntax),
        op => Ok(Condition {
            operador: op,
            valores: (col.to_string(), val.to_string()),
        }),
    }
}

///
/// Crea una in clause
///
fn make_in_clause(cond: String) -> Result<String, TypeError> {
    let cond_vec = cond.split("IN").collect::<Vec<&str>>();

    if cond_vec.len() != 2 {
        return Err(TypeError::InvalidSyntax);
    }

    let values_cls = cond_vec[1].replace(['(', ')'], "");
    let col = cond_vec[0].replace(' ', "");

    let mut in_clause = String::new();

    for (i, value) in values_cls.split("AND").enumerate() {
        if i != 0 {
            in_clause.push_str(" AND ");
        }

        in_clause.push_str(&col);
        in_clause.push_str(" = ");
        in_clause.push_str(value.replace(' ', "").as_str());
    }

    Ok(in_clause)
}

///
/// Crea la Expresion de busqueda
/// Si no se puede crear devuelve InvalidSintax.
///
pub fn get_condition(
    condition: &str,
    pk: &mut HashMap<String, String>,
) -> Result<Expresion, TypeError> {
    let mut cond_cls = condition.trim().replace(';', "").to_string();

    if cond_cls.starts_with('(') && cond_cls.ends_with(')') {
        return get_condition(&cond_cls[1..cond_cls.len() - 1], pk);
    }

    if let Some(op) = cond_cls.split_whitespace().collect::<Vec<&str>>().get(1) {
        if *op == "IN" {
            cond_cls = make_in_clause(cond_cls)?;
        }
    }

    if cond_cls.starts_with("NOT ") {
        let cond_not = cond_cls
            .strip_prefix("NOT ")
            .ok_or(TypeError::InvalidSyntax)?;
        return Ok(Expresion::Not(Box::new(get_condition(cond_not, pk)?)));
    }

    if let Some((left, right)) = cond_cls.split_once(" AND ") {
        return Ok(Expresion::And(
            Box::new(get_condition(left, pk)?),
            Box::new(get_condition(right, pk)?),
        ));
    }

    if let Some((left, right)) = cond_cls.split_once(" OR ") {
        return Ok(Expresion::Or(
            Box::new(get_condition(left, pk)?),
            Box::new(get_condition(right, pk)?),
        ));
    }

    Ok(Expresion::Condition(make_condition(cond_cls.as_str(), pk)?))
}

///
/// Evalua la Condition de busqueda
/// Si no se encuentra la columna a compare devuelve InvalidColumn
///
fn eval(c: &Condition, line: &HashMap<String, String>) -> Result<bool, TypeError> {
    let (indice1, value_cmp) = &c.valores;

    if let Some(value) = line.get(indice1) {
        Ok(compare(value_cmp.as_str(), value, &c.operador))
    } else {
        Err(TypeError::InvalidSyntax)
    }
}

///
/// Evalua una condicion sobre una linea
///
pub fn eval_condition(cond: &Expresion, line: &HashMap<String, String>) -> Result<bool, TypeError> {
    let condition: bool = match cond {
        Expresion::Condition(c) => eval(c, line)?,
        Expresion::And(c_izq, c_der) => {
            eval_condition(c_izq, line)? && eval_condition(c_der, line)?
        }
        Expresion::Not(c) => !eval_condition(c, line)?,
        Expresion::Or(c_izq, c_der) => eval_condition(c_izq, line)? || eval_condition(c_der, line)?,
        Expresion::All => true,
    };

    Ok(condition)
}

///
/// Compara los Stings recibidos
///
pub fn cmp_str(compare: &str, actual: &str, operador: &Operador) -> bool {
    match operador {
        Operador::Igual => compare == actual,
        Operador::Mayor => compare < actual,
        Operador::MayorOIgual => compare <= actual,
        Operador::Menor => compare > actual,
        Operador::MenorOIgual => compare >= actual,
        Operador::Error => false,
    }
}

///
/// Compara los enteros recibidos
///
pub fn cmp_int(compare: &isize, actual: &isize, operador: &Operador) -> bool {
    match operador {
        Operador::Igual => compare == actual,
        Operador::Mayor => compare < actual,
        Operador::MayorOIgual => compare <= actual,
        Operador::Menor => compare > actual,
        Operador::MenorOIgual => compare >= actual,
        Operador::Error => false,
    }
}

///
/// Devuelve true si un &str es numerico
///
fn is_num(str: &str) -> bool {
    str.chars().all(|ch: char| ch.is_numeric())
}

///
/// Compara 2 &str con el operador pasado por parametro
/// Si los 2 &str se pueden representar como numero los compara numericamente
///
fn compare(valor1: &str, valor2: &str, op: &Operador) -> bool {
    if is_num(valor1) && is_num(valor2) {
        cmp_int(
            &valor1.parse::<isize>().unwrap_or(0),
            &valor2.parse::<isize>().unwrap_or(0),
            op,
        )
    } else {
        cmp_str(valor1, valor2, op)
    }
}
