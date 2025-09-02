FROM rust:1.81

WORKDIR /cassandra
RUN apt-get update 
RUN apt-get install -y net-tools iputils-ping

COPY src/ src
COPY Cargo.toml .
COPY src/nodos/config .

RUN cargo build --bin new_node 

RUN mkdir hints
RUN mkdir KEYSPACES
RUN touch KEYSPACES/info

CMD ["./target/debug/new_node"]
