#!/bin/bash

n=$1

for i in $(seq $n)
do
	./target/debug/new_node >> node_logs &
done

echo "NODOS -------------------------------------"
ps -ef | grep new_node | grep -v grep
echo "PUERTOS -------------------------------------"
netstat -tulnp 2>/dev/null | grep target | grep deb 
