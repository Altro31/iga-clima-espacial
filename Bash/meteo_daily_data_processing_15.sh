#! /bin/bash

#El Script procesa los archivos .txt generados por la estación meteorologica del IGA y genera un archivo .csv que inserta en la BBDD stations_metrics de postgresql

#El Script debará ser copiado en el mismo path que los .txt generados por la estación y poseer permiso de ejecución: chmod 700 meteo_daily_data_processing_9.sh
#Se deben conceder permisos de lectura, escritura y ejecución solo al usuario que ejecutará el script, el resto de los usuarios del SO no deben poseer ningun permiso
#sobre el Script por problemas de seguridad de usuario y clave de postgresql
#El Script se ejecuta automaticamente 1 vez al dia a través del crontab: 
#@daily server_username /path_to_txt_files/meteo_daily_data_processing_9.sh > /dev/null 2>&1
# Ó
#@daily server_username /path_to_txt_files/meteo_daily_data_processing_9.sh >> /path_to_txt_files/meteo.log
#por si se desea que los errores se guarden en un .log																		
#El servidor tiene que tener instalado el cliente psql de postgresql para realizar las queries sql: sudo apt install postgresql-client

#Nota: 	En la carpeta de los txt no deberia existir otros archivos .txt que no sean los que genera la estación meteorológica con el formato YYYY-MM-DD.txt
#		de lo contrario otros .txt, podrían ser también procesados originándose errores

#Autor:		Heykel Hernandez Hernandez
#Instituto:	Instituto de Geofísica y Astronomía
#Email:		heykelh33@gmail.com; heykel@iga.cu

####################---INICIO DEL SCRIPT---#########################################

###-Declaración de variables--#######

db_credencials="postgresql://heykel:amparo6802@localhost:5432"

#echo $db_credencials												#for debugging

####################################

#if [ ! -e meteo.log ]; then	touch meteo.log ;	fi						#creacion si no existe del archivo meteo.log para los logs 														

function last_csv_inserted_query(){
	#guarda en la variable last_csv_inserted el resultado de la consulta que es el nombre del último csv insertado 
	last_csv_inserted=$(psql $db_credencials/stations_metrics -c "select file_name from csv_file order by id desc limit 1;")

	last_csv_inserted=$(echo $last_csv_inserted | tr -cd '[[:digit:]]'| sed 's/.$//')
	
	[ -z "$last_csv_inserted" ] && last_csv_inserted=0							#si last_csv_inserted es null significa que nunca se ha insertado nada a la BD
	
	echo "la variable last_csv_inserted es: $last_csv_inserted"					#for debugging
}


function csv_file_db_inserting(){

	for csv_file in 20[2-9][0-9]-[0-1][0-9]-[0-3][0-9].csv								#for loop para cada archivo csv con el pattern matching 20[2-9][0-9]-[0-1][0-9]-[0-3][0-9].txt
	
	do
		csv_file_basename=$(basename $csv_file .csv|tr -d '-')  						#guarda en txt_file_basename el valor de la variable txt_file sin el .txt ni
 																						#los guiones "-" para convertirlo en un numero para comparar
			
		if [ $csv_file_basename -gt $last_csv_inserted ]; then 							#compara las variables csv_file_basename y last_csv_inserted
 	# 																					#y ejecuta lo que está dentro del if si csv_file_basename > last_csv_inserted
			echo "$csv_file addition to BD station_metrics"
			
			#echo "$csv_file_basename > $last_txt_processed"
		
			ok_csv_file=$(psql -t $db_credencials/stations_metrics   -c "insert into csv_file(file_name, inserted_date_time) values ('$(basename $csv_file .csv).txt', now());")
		
			if [ -z "$ok_csv_file" ]; then				#si la variable ok_csv_file es null
				echo "ok_csv_file is null---> hay errores"
				
			fi
			
			ok_metrics=$(psql -t $db_credencials/stations_metrics  -c "\copy metrics(date_time, id_station,  wind_min_dir,\
			  wind_ave_dir,  wind_max_dir, wind_min_speed, wind_ave_speed, wind_max_speed, temperature, humidity,  pressure,\
			   rain_accum, rain_duration, rain_intensity,  hail_accum, hail_duration, hail_intensity, file_name) from '$csv_file' DELIMITER ','")
			
			if [ -z "$ok_metrics" ]; then				#si la variable ok_metrics es null significa que no se pudo hacer la insersion a la BD por algun tipo error
				
				echo "ok_metrics is null ---> hay errores"
				
				psql $db_credencials/stations_metrics   -c "delete from csv_file where file_name='$(basename $csv_file .csv).txt';" #elimina el registro de la la insersion del csv a la tabla csv_file

				mv $csv_file $(basename $csv_file .csv).txt  files_rejected
				#guarde los .csv y .txt en un carpeta llamada files_rejected para revisarlos manualmente, corregir posibles errores e introducirlos a la BD
			fi
				
		fi
	
	done

	last_csv_inserted_query							#actualiza el valor de last_csv_inserted con el ultimo .csv insertado

}

function txt_file_processing(){

	for txt_file in 20[2-9][0-9]-[0-1][0-9]-[0-3][0-9].txt								#for loop para cada archivo txt con el pattern matching 20[2-9][0-9]-[0-1][0-9]-[0-3][0-9].txt
	
	do
		txt_file_basename=$(basename $txt_file .txt|tr -d '-')  						#guarda en txt_file_basename el valor de la variable txt_file sin el .txt ni
 																						#los guiones "-" para convertirlo en un numero para comparar
		
		if [ $txt_file_basename -gt $last_txt_processed ]; then 						#compara las variables txt_file_basename y last_txt_processed
 																						#y ejecuta lo que está dentro del if si txt_file_basename > last_txt_processed
			echo "$txt_file processing"
			
			tr -d 'aA-zZ = [:blank:] # \r' < $txt_file | sed "s/,/ /1; s/$/,$txt_file/g" | awk -F, -v OFS=',' '$2="meteo_IGA"' > $(basename $txt_file .txt).csv
			#coge el archivo txt llamado igual a la variable $txt_file de la carpeta donde está el Script, elimina en todas las letras, signo de "=", los espacios en blanco y el retorno de carro,
			#une la columna 1 y 2 en una sola columna y cambia el contenido de la nueva columna 2 por "meteo_IGA" que es el nombre de la estación meteorológica del IGA, guarda todos los cambios 
			#en un nuevo archivo llamado con el valor de la variable $txt_file pero sin el ".txt" y le agrega la extensión ".csv"

		fi
	done
}

systemctl is-active --quiet postgresql && postgresql_active=1 || postgresql_active=0	#para saber si el servicio de postgresql esta activo
																						#postgresql_active=1 significa postgresql activo
																						#postgresql_active=0 significa postgresql no activo

if [[ "$postgresql_active" -eq 1  ]]; then  #postgresql esta activo, se puede consultar la BD

	echo "postgresql is active"
	
	last_csv_inserted_query 						#guarda en last_csv_inserted el nombre del ultimo .csv insertado 
	csv_file_db_inserting							#inserta los .csv que hayan sido creados con fechas superiores a last_csv_inserted
	
	last_txt_processed=$last_csv_inserted 			#iguala la variable las_csv_inserted a last_txt_processed para que procese los nuevos .txt
	txt_file_processing								#procesa los .txt y genera los .csv correspondientes
	csv_file_db_inserting							#inserta los .csv nuevos

else
	echo "postgresql not active"
	
	last_txt_processed=$(ls -t *.csv | head -n1) #busca el ultimo csv creado y se toma como el ultimo insertado
	
	[ -z "$last_txt_processed" ] && last_txt_processed=0 || last_txt_processed=$(basename $last_txt_processed .csv|tr -d '-')
	
	echo "la variable last_txt_processed es igual: $last_txt_processed"
	
	txt_file_processing								#procesa los .txt y genera los .csv correspondientes
fi


####################---FIN DEL SCRIPT---#########################################


#######cuando el comando psql da error imprime esto en pantalla psql: error: FATAL:  no existe la base de datos «stations_metrics» pero sigue ejecutando el script


