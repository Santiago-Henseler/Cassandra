# Taller de Programacion adq

## Integrantes
Santiago Henseler, Juan Martín Nazarian, Federico Nicolás Pagnotta Lemes, Santiago Testa

## Informe

https://docs.google.com/document/d/1na8YQo8S7n7wPgx9EEUanPgOtUi2WkzGzmalNcFlT0E/edit?usp=sharing

## Como usar 

A continuacion se detallan los pasos para compilar y ejecutar el programa.

### Compilación

        cargo build

### Ejecución

* Levantar el cluster: 

        docker-compose up --build

* Para levantar un nodo (se debe contar con la imagen cassandra-node, construida en comando anterior): 

       docker run --network cassandra-net --ip 172.20.10.10 --name 172-20-10-10 --hostname 172-20-10-10 cassandra-node

* Para utilizar el programa por consola e ingresar queries (luego de levantar los nodos): 

        cargo run --bin console

* Para utilizar el programa de prueba de funcionamiento de la base de datos 

	cargo run --bin count_keys 

* Para utilizar la aplicación del mapa con los aeropuertos: 

        cargo run --bin main --features=gui
	
## Como testear

* Unitarios

        cargo test

* Integracion

	cargo test --test <nombre_de_test>

	cargo test --test '*' (Todos los tests)


